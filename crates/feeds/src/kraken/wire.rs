//! Raw Kraken payloads.

use screeners_core::{Candle, Ticker};
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::{FeedError, parse_num};

/// REST replies carry an `error` list; empty means success.
#[derive(Deserialize)]
pub(super) struct Envelope<T> {
    #[serde(default)]
    error: Vec<String>,
    result: Option<T>,
}

impl<T> Envelope<T> {
    pub(super) fn into_result(self) -> Result<T, FeedError> {
        if !self.error.is_empty() {
            return Err(FeedError::Api(format!("kraken: {}", self.error.join(", "))));
        }
        self.result.ok_or_else(|| FeedError::Parse("kraken reply without result".into()))
    }
}

#[derive(Deserialize)]
pub(super) struct AssetPair {
    pub altname: String,
    #[serde(default)]
    pub wsname: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub pair_decimals: Option<u8>,
}

/// REST ticker: arrays of [today, last 24 hours] for most fields.
#[derive(Deserialize)]
pub(super) struct RestTicker {
    /// Last trade: [price, lot volume].
    c: Vec<String>,
    /// Volume: [today, 24h].
    v: Vec<String>,
    /// Volume-weighted average price: [today, 24h].
    p: Vec<String>,
    l: Vec<String>,
    h: Vec<String>,
    /// Today's opening price (since 00:00 UTC).
    o: String,
}

impl RestTicker {
    pub(super) fn to_ticker(&self, now: i64) -> Result<Ticker, FeedError> {
        let at = |v: &[String], i: usize| -> Result<f64, FeedError> {
            parse_num(v.get(i).ok_or_else(|| FeedError::Parse("short kraken ticker".into()))?)
        };
        let volume = at(&self.v, 1)?;
        Ok(Ticker {
            last: at(&self.c, 0)?,
            open_24h: parse_num(&self.o)?,
            high_24h: at(&self.h, 1)?,
            low_24h: at(&self.l, 1)?,
            base_volume_24h: volume,
            quote_volume_24h: volume * at(&self.p, 1)?,
            event_time: now,
        })
    }
}

/// OHLC rows: `[time (s), open, high, low, close, vwap, volume, count]`.
pub(super) fn ohlc_rows(rows: &serde_json::Value) -> Result<Vec<Candle>, FeedError> {
    let rows = rows.as_array().ok_or_else(|| FeedError::Parse("ohlc is not a list".into()))?;
    rows.iter()
        .map(|r| {
            let r =
                r.as_array().ok_or_else(|| FeedError::Parse("ohlc row is not a list".into()))?;
            let num = |i: usize| -> Result<f64, FeedError> {
                match r.get(i) {
                    Some(serde_json::Value::String(s)) => parse_num(s),
                    Some(serde_json::Value::Number(n)) => {
                        n.as_f64().ok_or_else(|| FeedError::Parse("bad number".into()))
                    }
                    _ => Err(FeedError::Parse(format!("short ohlc row: {r:?}"))),
                }
            };
            Ok(Candle {
                open_time: r
                    .first()
                    .and_then(serde_json::Value::as_i64)
                    .ok_or_else(|| FeedError::Parse("bad ohlc time".into()))?
                    * 1000,
                open: num(1)?,
                high: num(2)?,
                low: num(3)?,
                close: num(4)?,
                volume: num(6)?,
                taker_buy_volume: None,
            })
        })
        .collect()
}

/// WebSocket v2 messages we care about. Anything else fails to parse and is
/// skipped (heartbeats, status, subscription acks, pongs).
#[derive(Deserialize)]
#[serde(tag = "channel", rename_all = "lowercase")]
pub(super) enum WsMessage {
    Ticker { data: Vec<WsTicker> },
    Ohlc { data: Vec<WsOhlc> },
}

#[derive(Deserialize)]
pub(super) struct WsTicker {
    pub symbol: String,
    last: f64,
    /// Base volume over 24 hours.
    volume: f64,
    vwap: f64,
    low: f64,
    high: f64,
    /// Price change over 24 hours.
    change: f64,
}

impl WsTicker {
    pub(super) fn to_ticker(&self, now: i64) -> Ticker {
        Ticker {
            last: self.last,
            open_24h: self.last - self.change,
            high_24h: self.high,
            low_24h: self.low,
            base_volume_24h: self.volume,
            quote_volume_24h: self.volume * self.vwap,
            event_time: now,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct WsOhlc {
    pub symbol: String,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
    interval_begin: String,
    pub interval: u32,
}

pub(super) fn ws_ohlc_candle(bar: &WsOhlc) -> Result<Candle, FeedError> {
    let begin = OffsetDateTime::parse(&bar.interval_begin, &Rfc3339)
        .map_err(|e| FeedError::Parse(format!("bad interval_begin: {e}")))?;
    let ms = i64::try_from(begin.unix_timestamp_nanos() / 1_000_000)
        .map_err(|_| FeedError::Parse("time out of range".into()))?;
    Ok(Candle {
        open_time: ms,
        open: bar.open,
        high: bar.high,
        low: bar.low,
        close: bar.close,
        volume: bar.volume,
        taker_buy_volume: None,
    })
}
