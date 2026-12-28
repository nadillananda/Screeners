//! Raw OKX payloads.

use screeners_core::{Candle, Ticker};
use serde::Deserialize;

use crate::{FeedError, parse_num};

/// Every REST reply: `code` "0" means success.
#[derive(Deserialize)]
pub(super) struct Envelope<T> {
    code: String,
    #[serde(default)]
    msg: String,
    #[serde(default = "Vec::new")]
    data: Vec<T>,
}

impl<T> Envelope<T> {
    pub(super) fn into_data(self) -> Result<Vec<T>, FeedError> {
        if self.code == "0" {
            Ok(self.data)
        } else {
            Err(FeedError::Api(format!("okx {}: {}", self.code, self.msg)))
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Instrument {
    pub inst_id: String,
    pub base_ccy: String,
    pub quote_ccy: String,
    pub state: String,
    #[serde(default)]
    pub tick_sz: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OkxTicker {
    pub inst_id: String,
    last: String,
    open24h: String,
    high24h: String,
    low24h: String,
    /// Base asset volume.
    vol24h: String,
    /// Quote asset volume, for spot.
    vol_ccy24h: String,
    ts: String,
}

impl OkxTicker {
    pub(super) fn to_ticker(&self) -> Result<Ticker, FeedError> {
        Ok(Ticker {
            last: parse_num(&self.last)?,
            open_24h: parse_num(&self.open24h)?,
            high_24h: parse_num(&self.high24h)?,
            low_24h: parse_num(&self.low24h)?,
            base_volume_24h: parse_num(&self.vol24h)?,
            quote_volume_24h: parse_num(&self.vol_ccy24h)?,
            event_time: self.ts.parse().unwrap_or_default(),
        })
    }
}

/// `[ts, open, high, low, close, vol, volCcy, volCcyQuote, confirm]`
pub(super) fn row_to_candle(row: &[String]) -> Result<Candle, FeedError> {
    let field =
        |i: usize| row.get(i).ok_or_else(|| FeedError::Parse(format!("short candle row: {row:?}")));
    Ok(Candle {
        open_time: field(0)?.parse().map_err(|_| FeedError::Parse("bad candle time".into()))?,
        open: parse_num(field(1)?)?,
        high: parse_num(field(2)?)?,
        low: parse_num(field(3)?)?,
        close: parse_num(field(4)?)?,
        volume: parse_num(field(5)?)?,
        taker_buy_volume: None,
    })
}

#[derive(Deserialize)]
pub(super) struct WsPush {
    pub arg: WsArg,
    pub data: Vec<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WsArg {
    pub channel: String,
    pub inst_id: String,
}
