//! Exchange adapters.
//!
//! Each adapter implements [`Feed`]: it connects to one exchange's public
//! endpoints, converts what it receives into [`MarketEvent`]s and keeps
//! reconnecting until the engine goes away. Exchange-specific structs stay
//! private to their module.

use std::error::Error;
use std::fmt;
use std::future::Future;

use screeners_core::{Exchange, MarketEvent};
use tokio::sync::mpsc;

mod backoff;
pub mod binance;

pub use backoff::Backoff;

pub trait Feed: Send + 'static {
    fn exchange(&self) -> Exchange;

    /// Runs until `events` is closed. Network errors are handled inside with
    /// backoff; they never end the feed.
    fn run(self, events: mpsc::Sender<MarketEvent>) -> impl Future<Output = ()> + Send;
}

#[derive(Debug, thiserror::Error)]
pub enum FeedError {
    #[error("http request failed")]
    Http(#[from] reqwest::Error),
    #[error("websocket failed")]
    Ws(#[from] tokio_tungstenite::tungstenite::Error),
    #[error("unexpected payload: {0}")]
    Parse(String),
    /// The engine dropped its receiver. Not an error, just time to stop.
    #[error("event channel closed")]
    Closed,
}

impl From<mpsc::error::SendError<MarketEvent>> for FeedError {
    fn from(_: mpsc::error::SendError<MarketEvent>) -> Self {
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
