//! Raw Binance payloads. Kept private so the rest of the app only sees
//! exchange-neutral types.

use serde::Deserialize;
use serde::de::IgnoredAny;

use screeners_core::{Candle, Ticker};

use crate::{FeedError, parse_num};

#[derive(Deserialize)]
pub(super) struct ExchangeInfo {
    pub symbols: Vec<SymbolInfo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SymbolInfo {
    pub symbol: String,
    pub status: String,
    pub base_asset: String,
    pub quote_asset: String,
    #[serde(default)]
    pub is_spot_trading_allowed: bool,
    #[serde(default)]
    pub filters: Vec<SymbolFilter>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SymbolFilter {
    pub filter_type: String,
    #[serde(default)]
    pub tick_size: Option<String>,
}

impl SymbolInfo {
    /// Decimal places of the `PRICE_FILTER` tick size.
    pub fn price_decimals(&self) -> Option<u8> {
        self.filters
            .iter()
            .find(|f| f.filter_type == "PRICE_FILTER")
            .and_then(|f| f.tick_size.as_deref())
            .and_then(screeners_core::decimals_from_tick)
    }
}

/// `GET /api/v3/ticker/24hr?type=MINI` row.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RestMiniTicker {
    pub symbol: String,
    pub last_price: String,
    pub open_price: String,
    pub high_price: String,
    pub low_price: String,
    pub volume: String,
    pub quote_volume: String,
    pub close_time: i64,
}

impl RestMiniTicker {
    pub fn to_ticker(&self) -> Result<Ticker, FeedError> {
        Ok(Ticker {
            last: parse_num(&self.last_price)?,
            open_24h: parse_num(&self.open_price)?,
            high_24h: parse_num(&self.high_price)?,
            low_24h: parse_num(&self.low_price)?,
            base_volume_24h: parse_num(&self.volume)?,
            quote_volume_24h: parse_num(&self.quote_volume)?,
            event_time: self.close_time,
        })
    }
}

/// One element of the `!miniTicker@arr` stream.
#[derive(Deserialize)]
pub(super) struct StreamMiniTicker {
    #[serde(rename = "E")]
    pub event_time: i64,
    pub s: String,
    pub c: String,
    pub o: String,
    pub h: String,
    pub l: String,
    pub v: String,
    pub q: String,
}

impl StreamMiniTicker {
    pub fn to_ticker(&self) -> Result<Ticker, FeedError> {
        Ok(Ticker {
            last: parse_num(&self.c)?,
            open_24h: parse_num(&self.o)?,
            high_24h: parse_num(&self.h)?,
            low_24h: parse_num(&self.l)?,
            base_volume_24h: parse_num(&self.v)?,
            quote_volume_24h: parse_num(&self.q)?,
            event_time: self.event_time,
        })
    }
}

/// REST kline row: `[open_time, open, high, low, close, volume, close_time,
/// quote_volume, trades, taker_buy_base_volume, taker_buy_quote_volume, _]`.
pub(super) type RestKline = (
    i64,
    String,
    String,
    String,
    String,
    String,
    i64,
    IgnoredAny,
    IgnoredAny,
    String,
    IgnoredAny,
    IgnoredAny,
);

pub(super) fn rest_kline_to_candle(k: &RestKline) -> Result<Candle, FeedError> {
    Ok(Candle {
        open_time: k.0,
        open: parse_num(&k.1)?,
        high: parse_num(&k.2)?,
        low: parse_num(&k.3)?,
        close: parse_num(&k.4)?,
        volume: parse_num(&k.5)?,
        taker_buy_volume: parse_num(&k.9).ok(),
    })
}

#[derive(Deserialize)]
pub(super) struct KlineEvent {
    pub s: String,
    pub k: StreamKline,
}

#[derive(Deserialize)]
pub(super) struct StreamKline {
    pub t: i64,
    pub o: String,
    pub h: String,
    pub l: String,
    pub c: String,
    pub v: String,
    /// Taker buy base volume.
    #[serde(rename = "V", default)]
    pub taker_buy: Option<String>,
    /// Interval, e.g. `1h`. Part of the stream name.
    pub i: String,
    /// True when this is the final update for the bar.
    pub x: bool,
}

impl StreamKline {
    pub fn to_candle(&self) -> Result<Candle, FeedError> {
        Ok(Candle {
            open_time: self.t,
            open: parse_num(&self.o)?,
            high: parse_num(&self.h)?,
            low: parse_num(&self.l)?,
            close: parse_num(&self.c)?,
            volume: parse_num(&self.v)?,
            taker_buy_volume: self.taker_buy.as_deref().and_then(|v| parse_num(v).ok()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_decimals_come_from_the_price_filter() {
        let info: SymbolInfo = serde_json::from_str(
            r#"{"symbol":"USDCUSDT","status":"TRADING","baseAsset":"USDC","quoteAsset":"USDT",
                "isSpotTradingAllowed":true,"filters":[
                  {"filterType":"PRICE_FILTER","minPrice":"0.00010000","maxPrice":"2.00000000","tickSize":"0.00010000"},
                  {"filterType":"LOT_SIZE","minQty":"1.00000000","maxQty":"9000000.00000000","stepSize":"1.00000000"}]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(info.price_decimals(), Some(4));
    }

    #[test]
    fn parses_stream_mini_ticker() {
        let raw = include_str!("../../tests/fixtures/binance_mini_ticker_arr.json");
        let rows: Vec<StreamMiniTicker> = serde_json::from_str(raw).unwrap_or_default();
        assert_eq!(rows.len(), 2);
        let t = rows[0].to_ticker().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(rows[0].s, "BTCUSDT");
        assert!((t.change_pct() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn parses_kline_event() {
        let raw = include_str!("../../tests/fixtures/binance_kline.json");
        let ev: KlineEvent = serde_json::from_str(raw).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(ev.s, "ETHUSDT");
        assert!(!ev.k.x);
        assert_eq!(ev.k.to_candle().map(|c| c.close).ok(), Some(3012.5));
    }

    #[test]
    fn parses_rest_kline() {
        let raw = r#"[[1700000000000,"1.0","2.0","0.5","1.5","100.0",1700003599999,"150.0",42,"50.0","75.0","0"]]"#;
        let rows: Vec<RestKline> = serde_json::from_str(raw).unwrap_or_else(|e| panic!("{e}"));
        let c = rest_kline_to_candle(&rows[0]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c.open_time, c.high, c.volume), (1_700_000_000_000, 2.0, 100.0));
    }
}
