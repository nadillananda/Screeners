//! Raw Coinbase Exchange payloads.

use screeners_core::{Candle, Ticker};
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::{FeedError, parse_num};

#[derive(Deserialize)]
pub(super) struct Product {
    pub id: String,
    pub base_currency: String,
    pub quote_currency: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub quote_increment: String,
    #[serde(default)]
    pub trading_disabled: bool,
    #[serde(default)]
    pub cancel_only: bool,
}

impl Product {
    pub(super) fn tradable(&self) -> bool {
        self.status == "online" && !self.trading_disabled && !self.cancel_only
    }
}

/// REST candle row: `[time (s), low, high, open, close, volume]`.
pub(super) fn candle_row(row: &[f64; 6]) -> Candle {
    let [time, low, high, open, close, volume] = *row;
    Candle { open_time: time as i64 * 1000, open, high, low, close, volume, taker_buy_volume: None }
}

/// Feed messages we use. Subscription acks, heartbeats and `last_match`
/// (an older trade sent once on subscribe) all parse as `Other`.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum WsMessage {
    Ticker(WsTicker),
    Match(WsMatch),
    Error {
        #[serde(default)]
        message: String,
        #[serde(default)]
        reason: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub(super) struct WsTicker {
    pub product_id: String,
    price: Option<String>,
    open_24h: Option<String>,
    /// Base volume over the last 24 hours.
    volume_24h: Option<String>,
    low_24h: Option<String>,
    high_24h: Option<String>,
    time: Option<String>,
}

impl WsTicker {
    pub(super) fn to_ticker(&self, now: i64) -> Option<Ticker> {
        let num = |v: &Option<String>| v.as_deref().and_then(|s| parse_num(s).ok());
        let last = num(&self.price)?;
        let volume = num(&self.volume_24h).unwrap_or(0.0);
        Some(Ticker {
            last,
            open_24h: num(&self.open_24h).unwrap_or(last),
            high_24h: num(&self.high_24h).unwrap_or(last),
            low_24h: num(&self.low_24h).unwrap_or(last),
            base_volume_24h: volume,
            // Coinbase reports base volume only.
            quote_volume_24h: volume * last,
            event_time: self.time.as_deref().and_then(parse_ms).unwrap_or(now),
        })
    }
}

#[derive(Deserialize)]
pub(super) struct WsMatch {
    pub product_id: String,
    price: String,
    size: String,
    time: String,
}

/// One trade: when (Unix ms), at what price, how much (base asset).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Trade {
    pub at: i64,
    pub price: f64,
    pub size: f64,
}

impl WsMatch {
    pub(super) fn trade(&self) -> Result<Trade, FeedError> {
        let at = parse_ms(&self.time)
            .ok_or_else(|| FeedError::Parse(format!("bad trade time {:?}", self.time)))?;
        Ok(Trade { at, price: parse_num(&self.price)?, size: parse_num(&self.size)? })
    }
}

/// RFC 3339 time, e.g. `2026-12-23T10:15:00.123456Z`, as Unix milliseconds.
pub(super) fn parse_ms(s: &str) -> Option<i64> {
    let t = OffsetDateTime::parse(s, &Rfc3339).ok()?;
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).ok()
}

/// Unix milliseconds as RFC 3339, for REST time ranges.
pub(super) fn format_ms(ms: i64) -> Result<String, FeedError> {
    OffsetDateTime::from_unix_timestamp(ms.div_euclid(1000))
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .ok_or_else(|| FeedError::Parse(format!("time out of range: {ms}")))
}
