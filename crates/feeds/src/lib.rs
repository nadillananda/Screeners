//! Exchange adapters.
//!
//! Every exchange implements [`spot::SpotApi`]: list pairs, read tickers,
//! load candles, and describe its live candle stream. [`spot::run`] turns any
//! of them into [`MarketEvent`]s for the engine, and [`hub::KlineHub`] shares
//! one live-candle connection per exchange between many viewers.
//!
//! Exchange-specific payload structs stay private to their module, so the
//! rest of the app only ever sees exchange-neutral types.
//!
//! [`MarketEvent`]: screeners_core::MarketEvent

use std::error::Error;
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod backoff;
pub mod binance;
pub mod bybit;
pub mod coinbase;
pub mod depth;
pub mod futures;
pub mod hub;
pub mod info;
pub mod kraken;
pub mod okx;
pub mod spot;
mod venue;

pub use backoff::Backoff;
pub use venue::{Venue, VenueConfig};

#[derive(Debug, thiserror::Error)]
pub enum FeedError {
    #[error("http request failed")]
    Http(#[from] reqwest::Error),
    #[error("websocket failed")]
    Ws(#[from] tokio_tungstenite::tungstenite::Error),
    #[error("unexpected payload: {0}")]
    Parse(String),
    /// The exchange answered with an error code in its own envelope.
    #[error("exchange error: {0}")]
    Api(String),
    /// The source said to slow down (HTTP 429), maybe with how long to wait.
    #[error("rate limited by the source")]
    RateLimited(Option<Duration>),
    /// The engine dropped its receiver. Not an error, just time to stop.
    #[error("event channel closed")]
    Closed,
}

impl<T> From<tokio::sync::mpsc::error::SendError<T>> for FeedError {
    fn from(_: tokio::sync::mpsc::error::SendError<T>) -> Self {
        Self::Closed
    }
}

/// Displays an error followed by all of its causes, e.g.
/// `http request failed: error sending request: dns error: ...`.
/// The root cause is usually the useful part when a feed cannot connect.
pub struct ErrorChain<'a>(pub &'a dyn Error);

impl fmt::Display for ErrorChain<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)?;
        let mut source = self.0.source();
        while let Some(err) = source {
            write!(f, ": {err}")?;
            source = err.source();
        }
        Ok(())
    }
}

pub(crate) fn parse_num(s: &str) -> Result<f64, FeedError> {
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| FeedError::Parse(format!("not a number: {s:?}")))
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

pub(crate) fn http_client() -> Result<reqwest::Client, FeedError> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!("screeners/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15))
        .build()?)
}
