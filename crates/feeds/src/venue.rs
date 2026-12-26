//! The exchanges Screeners can connect to, behind one type.

use std::sync::Arc;

use screeners_core::{Candle, Exchange, Interval, MarketEvent};
use tokio::sync::mpsc;

use crate::FeedError;
use crate::binance::Binance;
use crate::bybit::Bybit;
use crate::coinbase::{self, Coinbase};
use crate::hub::StreamProtocol;
use crate::kraken::Kraken;
use crate::okx::Okx;
use crate::spot::{self, SpotApi, SpotConfig};

/// Where to reach one exchange's public market data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VenueConfig {
    pub rest_url: String,
    pub ws_url: String,
}

impl VenueConfig {
    /// Default public hosts. `None` when there is no adapter.
    pub fn default_for(exchange: Exchange) -> Option<Self> {
        let (rest, ws) = match exchange {
            // Binance's market-data-only hosts: all this app needs.
            Exchange::Binance => {
                ("https://data-api.binance.vision", "wss://data-stream.binance.vision")
            }
            Exchange::Okx => ("https://www.okx.com", "wss://ws.okx.com:8443"),
            Exchange::Bybit => ("https://api.bybit.com", "wss://stream.bybit.com"),
            Exchange::Kraken => ("https://api.kraken.com", "wss://ws.kraken.com"),
            Exchange::Coinbase => {
                ("https://api.exchange.coinbase.com", "wss://ws-feed.exchange.coinbase.com")
            }
        };
        Some(Self { rest_url: rest.into(), ws_url: ws.into() })
    }
}

/// One connected exchange. Cheap to clone.
#[derive(Clone)]
pub enum Venue {
    Binance(Arc<Binance>),
    Okx(Arc<Okx>),
    Bybit(Arc<Bybit>),
    Kraken(Arc<Kraken>),
    Coinbase(Arc<Coinbase>),
}

impl Venue {
    pub fn new(exchange: Exchange, cfg: VenueConfig) -> Result<Self, FeedError> {
        Ok(match exchange {
            Exchange::Binance => Self::Binance(Arc::new(Binance::new(cfg)?)),
            Exchange::Okx => Self::Okx(Arc::new(Okx::new(cfg)?)),
            Exchange::Bybit => Self::Bybit(Arc::new(Bybit::new(cfg)?)),
            Exchange::Kraken => Self::Kraken(Arc::new(Kraken::new(cfg)?)),
            Exchange::Coinbase => Self::Coinbase(Arc::new(Coinbase::new(cfg)?)),
        })
    }

    pub fn exchange(&self) -> Exchange {
        match self {
            Self::Binance(_) => Exchange::Binance,
            Self::Okx(_) => Exchange::Okx,
            Self::Bybit(_) => Exchange::Bybit,
            Self::Kraken(_) => Exchange::Kraken,
            Self::Coinbase(_) => Exchange::Coinbase,
        }
    }

    /// Most candles one history request returns on this exchange.
    pub fn page_limit(&self) -> u16 {
        match self {
            Self::Binance(_) | Self::Bybit(_) => 1000,
            Self::Okx(_) => 300,
            Self::Kraken(_) => 720,
            Self::Coinbase(_) => coinbase::PAGE,
        }
    }

    /// Spot pairs quoted in `quotes`. Mostly for diagnostics; the feed
    /// calls this itself.
    pub async fn pairs(&self, quotes: &[String]) -> Result<Vec<screeners_core::Pair>, FeedError> {
        match self {
            Self::Binance(api) => api.pairs(quotes).await,
            Self::Okx(api) => api.pairs(quotes).await,
            Self::Bybit(api) => api.pairs(quotes).await,
            Self::Kraken(api) => api.pairs(quotes).await,
            Self::Coinbase(api) => api.pairs(quotes).await,
        }
    }

    pub async fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> Result<Vec<Candle>, FeedError> {
        let limit = limit.min(self.page_limit());
        match self {
            Self::Binance(api) => api.candles(native, interval, limit, end_ms).await,
            Self::Okx(api) => api.candles(native, interval, limit, end_ms).await,
            Self::Bybit(api) => api.candles(native, interval, limit, end_ms).await,
            Self::Kraken(api) => api.candles(native, interval, limit, end_ms).await,
            Self::Coinbase(api) => api.candles(native, interval, limit, end_ms).await,
        }
    }

    pub fn kline_protocol(&self) -> Arc<dyn StreamProtocol> {
        match self {
            Self::Binance(api) => api.kline_protocol(),
            Self::Okx(api) => api.kline_protocol(),
            Self::Bybit(api) => api.kline_protocol(),
            Self::Kraken(api) => api.kline_protocol(),
            Self::Coinbase(api) => api.kline_protocol(),
        }
    }

    /// Runs the engine feed until `events` closes.
    pub async fn run(self, cfg: SpotConfig, events: mpsc::Sender<MarketEvent>) {
        match self {
            Self::Binance(api) => spot::run(api, cfg, events).await,
            Self::Okx(api) => spot::run(api, cfg, events).await,
            Self::Bybit(api) => spot::run(api, cfg, events).await,
            Self::Kraken(api) => spot::run(api, cfg, events).await,
            Self::Coinbase(api) => spot::run(api, cfg, events).await,
        }
    }
}
