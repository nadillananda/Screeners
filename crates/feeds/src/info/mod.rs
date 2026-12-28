//! Coin and market-wide numbers from outside the exchanges (ADR 0018):
//! market cap and dominance from CoinGecko, the Fear & Greed Index from
//! alternative.me. Each source runs in its own task, sends
//! [`MarketEvent`](screeners_core::MarketEvent)s like a feed, keeps its last
//! good values when a call fails, and backs off up to 15 minutes.

pub mod coingecko;
pub mod fear_greed;

use std::time::Duration;

use crate::Backoff;

/// Failures back off from a few seconds up to this long.
const MAX_BACKOFF: Duration = Duration::from_secs(15 * 60);

fn backoff() -> Backoff {
    Backoff::new(Duration::from_secs(5), MAX_BACKOFF)
}
