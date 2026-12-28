//! Binance spot adapter.
//!
//! Tickers come from the `!miniTicker@arr` stream (24h stats for every pair,
//! about once a second). Candles come from `<symbol>@kline_<interval>`
//! streams through the shared hub, with REST history first.
//!
//! Request weight: `exchangeInfo` (20) and `ticker/24hr` for all symbols
//! (80) run once at startup. Klines cost 2 each, so a 200-pair history load
//! spends about 400, well under the published 6,000 per minute.

mod klines;
mod rest;
mod stream;
mod wire;

use std::collections::HashMap;
use std::sync::Arc;

use screeners_core::{Candle, Exchange, Interval, MarketEvent, Pair, Ticker};
use tokio::sync::mpsc;

use crate::hub::StreamProtocol;
use crate::spot::SpotApi;
use crate::{FeedError, VenueConfig, http_client};

pub struct Binance {
    rest_url: String,
    ws_url: String,
    http: reqwest::Client,
}

impl Binance {
    pub fn new(cfg: VenueConfig) -> Result<Self, FeedError> {
        Ok(Self { rest_url: cfg.rest_url, ws_url: cfg.ws_url, http: http_client()? })
    }
}

impl SpotApi for Binance {
    fn exchange(&self) -> Exchange {
        Exchange::Binance
    }

    async fn pairs(&self, quotes: &[String]) -> Result<Vec<Pair>, FeedError> {
        rest::spot_pairs(&self.http, &self.rest_url, quotes).await
    }

    async fn tickers(&self) -> Result<Vec<(String, Ticker)>, FeedError> {
        rest::mini_tickers(&self.http, &self.rest_url).await
    }

    async fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> Result<Vec<Candle>, FeedError> {
        rest::klines(&self.http, &self.rest_url, native, interval, limit, end_ms).await
    }

    fn kline_protocol(&self) -> Arc<dyn StreamProtocol> {
        Arc::new(klines::BinanceKlines { ws_url: self.ws_url.clone() })
    }

    /// Weight 2 per klines call against 6,000 a minute: 40 ms keeps us under half.
    fn rest_gap(&self) -> std::time::Duration {
        std::time::Duration::from_millis(40)
    }

    async fn stream_tickers(
        self: Arc<Self>,
        ids: Arc<HashMap<String, String>>,
        events: mpsc::Sender<MarketEvent>,
    ) {
        stream::tickers(format!("{}/ws/!miniTicker@arr", self.ws_url), ids, events).await;
    }
}

pub(crate) fn pair_from_info(
    native: &str,
    base: &str,
    quote: &str,
    price_decimals: Option<u8>,
) -> Pair {
    Pair {
        exchange: Exchange::Binance,
        base: base.to_string(),
        quote: quote.to_string(),
        native: native.to_string(),
        price_decimals,
    }
}
