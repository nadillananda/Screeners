//! Raw Bybit v5 payloads.

use screeners_core::{Candle, Ticker};
use serde::Deserialize;

use crate::{FeedError, parse_num};

/// Every REST reply: `retCode` 0 means success.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Envelope<T> {
    ret_code: i64,
    #[serde(default)]
    ret_msg: String,
    result: Option<serde_json::Value>,
    #[serde(default)]
    time: i64,
    #[serde(skip)]
    _t: std::marker::PhantomData<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ListResult<T> {
    #[serde(default = "Vec::new")]
    pub list: Vec<T>,
    #[serde(default)]
    pub next_page_cursor: Option<String>,
    /// Copied from the envelope; not part of `result` on the wire.
    #[serde(skip)]
    pub time: i64,
}

impl<T: serde::de::DeserializeOwned> Envelope<T> {
    pub(super) fn into_result(self) -> Result<ListResult<T>, FeedError> {
        if self.ret_code != 0 {
            return Err(FeedError::Api(format!("bybit {}: {}", self.ret_code, self.ret_msg)));
        }
        let value =
            self.result.ok_or_else(|| FeedError::Parse("bybit reply without result".into()))?;
        let mut out: ListResult<T> =
            serde_json::from_value(value).map_err(|e| FeedError::Parse(e.to_string()))?;
        out.time = self.time;
        Ok(out)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Instrument {
    pub symbol: String,
    pub base_coin: String,
    pub quote_coin: String,
    pub status: String,
    #[serde(default)]
    pub price_filter: Option<PriceFilter>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PriceFilter {
    pub tick_size: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BybitTicker {
    pub symbol: String,
    last_price: String,
    prev_price24h: String,
    high_price24h: String,
    low_price24h: String,
    /// Base asset volume.
    volume24h: String,
    /// Quote asset volume.
    turnover24h: String,
}

impl BybitTicker {
    pub(super) fn to_ticker(&self, time: i64) -> Result<Ticker, FeedError> {
        Ok(Ticker {
            last: parse_num(&self.last_price)?,
            open_24h: parse_num(&self.prev_price24h)?,
            high_24h: parse_num(&self.high_price24h)?,
            low_24h: parse_num(&self.low_price24h)?,
            base_volume_24h: parse_num(&self.volume24h)?,
            quote_volume_24h: parse_num(&self.turnover24h)?,
            event_time: time,
        })
    }
}

/// `[startTime, open, high, low, close, volume, turnover]`
pub(super) type Kline = Vec<String>;

pub(super) fn row_to_candle(row: &[String]) -> Result<Candle, FeedError> {
    let field =
        |i: usize| row.get(i).ok_or_else(|| FeedError::Parse(format!("short kline row: {row:?}")));
    Ok(Candle {
        open_time: field(0)?.parse().map_err(|_| FeedError::Parse("bad kline time".into()))?,
        open: parse_num(field(1)?)?,
        high: parse_num(field(2)?)?,
        low: parse_num(field(3)?)?,
        close: parse_num(field(4)?)?,
        volume: parse_num(field(5)?)?,
        taker_buy_volume: None,
    })
}

#[derive(Deserialize)]
pub(super) struct WsKline {
    pub topic: String,
    pub data: Vec<WsKlineBar>,
}

#[derive(Deserialize)]
pub(super) struct WsKlineBar {
    start: i64,
    open: String,
    high: String,
    low: String,
    close: String,
    volume: String,
    pub confirm: bool,
}

impl WsKlineBar {
    pub(super) fn to_candle(&self) -> Result<Candle, FeedError> {
        Ok(Candle {
            open_time: self.start,
            open: parse_num(&self.open)?,
            high: parse_num(&self.high)?,
            low: parse_num(&self.low)?,
            close: parse_num(&self.close)?,
            volume: parse_num(&self.volume)?,
            taker_buy_volume: None,
        })
    }
}
