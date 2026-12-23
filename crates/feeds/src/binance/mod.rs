//! Binance spot adapter.
//!
//! Startup:
//! 1. Load spot pairs from `exchangeInfo` and keep those with a wanted quote.
//! 2. Load 24h mini tickers over REST, emit them, and pick the top N pairs by
//!    quote volume for candle tracking.
//! 3. Run two streams side by side:
//!    - `!miniTicker@arr` for 24h stats on every pair (about once a second).
//!    - kline streams for the top N. Each (re)connect subscribes first,
//!      backfills over REST, and only then starts reading, so live bars never
//!      arrive before the history they build on.
//!
//! Request weight: `exchangeInfo` (20) and `ticker/24hr` for all symbols (80)
//! run once at startup. Klines cost 2 each, so with the default top 200 every
//! kline reconnect spends about 400, well under the published 6,000 per minute.

mod hub;
mod rest;
mod stream;
mod wire;

pub use hub::{HubEvent, KlineHub, KlineWatch};
pub use rest::BinanceRest;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use screeners_core::{Exchange, Interval, MarketEvent, Pair};
use tokio::sync::mpsc;

use crate::{Backoff, ErrorChain, Feed, FeedError};

#[derive(Debug, Clone)]
pub struct BinanceConfig {
    /// REST base. Defaults to Binance's market-data-only host; the main
    /// `https://api.binance.com` serves the same endpoints.
    pub rest_url: String,
    /// WebSocket base. Defaults to the market-data-only stream host; the main
    /// one is `wss://stream.binance.com:9443`.
    pub ws_url: String,
    /// Quote assets to track, e.g. `USDT`, `USDC`.
    pub quotes: Vec<String>,
    /// How many pairs (by 24h quote volume) get candles and indicators.
    pub top_n: usize,
    pub interval: Interval,
    /// Closed candles to load per pair on connect.
    pub backfill: u16,
}

impl Default for BinanceConfig {
    fn default() -> Self {
        Self {
            rest_url: "https://data-api.binance.vision".into(),
            ws_url: "wss://data-stream.binance.vision".into(),
            quotes: vec!["USDT".into(), "USDC".into()],
            top_n: 200,
            interval: Interval::H1,
            backfill: 200,
        }
    }
}

pub struct Binance {
    cfg: BinanceConfig,
    http: reqwest::Client,
}

impl Binance {
    pub fn new(cfg: BinanceConfig) -> Result<Self, FeedError> {
        Ok(Self { cfg, http: http_client()? })
    }

    /// Steps 1 and 2 from the module docs. Returns the native symbol -> pair
    /// id map and the native symbols chosen for candles.
    async fn bootstrap(
        &self,
        events: &mpsc::Sender<MarketEvent>,
    ) -> Result<(HashMap<String, String>, Vec<String>), FeedError> {
        let pairs = rest::spot_pairs(&self.http, &self.cfg.rest_url, &self.cfg.quotes).await?;
        let ids: HashMap<String, String> =
            pairs.iter().map(|p| (p.native.clone(), p.id())).collect();
        tracing::info!(pairs = pairs.len(), "binance: loaded spot pairs");
        events.send(MarketEvent::Listing(pairs)).await?;

        let mut tickers = rest::mini_tickers(&self.http, &self.cfg.rest_url).await?;
        tickers.retain(|(symbol, _)| ids.contains_key(symbol));
        tickers.sort_by(|a, b| b.1.quote_volume_24h.total_cmp(&a.1.quote_volume_24h));
        let top: Vec<String> =
            tickers.iter().take(self.cfg.top_n).map(|(symbol, _)| symbol.clone()).collect();
        for (symbol, ticker) in tickers {
            if let Some(pair_id) = ids.get(&symbol) {
                events.send(MarketEvent::Ticker { pair_id: pair_id.clone(), ticker }).await?;
            }
        }
        Ok((ids, top))
    }
}

impl Feed for Binance {
    fn exchange(&self) -> Exchange {
        Exchange::Binance
    }

    async fn run(self, events: mpsc::Sender<MarketEvent>) {
        let mut backoff = Backoff::default();
        let (ids, top) = loop {
            match self.bootstrap(&events).await {
                Ok(found) => break found,
                Err(FeedError::Closed) => return,
                Err(err) => {
                    tracing::warn!(err = %ErrorChain(&err), "binance: bootstrap failed, retrying");
                    backoff.wait().await;
                }
            }
        };

        let ids = Arc::new(ids);
        let this = Arc::new(self);
        tokio::join!(
            stream::tickers(this.clone(), ids.clone(), events.clone()),
            stream::klines(this, ids, top, events),
        );
    }
}

fn http_client() -> Result<reqwest::Client, FeedError> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!("screeners/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15))
        .build()?)
}

pub(crate) fn pair_from_info(native: &str, base: &str, quote: &str) -> Pair {
    Pair {
        exchange: Exchange::Binance,
        base: base.to_string(),
        quote: quote.to_string(),
        native: native.to_string(),
    }
}
