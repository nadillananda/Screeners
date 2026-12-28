//! Coin and market-wide numbers from outside the exchanges (ADR 0018):
//! market cap and dominance from CoinGecko, the Fear & Greed Index from
//! alternative.me. Each source runs in its own task, sends
//! [`MarketEvent`](screeners_core::MarketEvent)s like a feed, keeps its last
//! good values when a call fails, and backs off up to 15 minutes.

pub mod coingecko;
pub mod fear_greed;

use std::sync::Arc;
use std::time::Duration;

use screeners_core::MarketEvent;

use crate::{Backoff, FeedError};

/// Failures back off from a few seconds up to this long.
const MAX_BACKOFF: Duration = Duration::from_secs(15 * 60);
/// After a 429, wait at least this long (keyless limits reset per minute).
const MIN_RATE_WAIT: Duration = Duration::from_secs(60);

/// Called with each event after a good refresh, so the app can keep the
/// last numbers across restarts.
pub type OnRefresh = Arc<dyn Fn(&MarketEvent) + Send + Sync>;

fn backoff() -> Backoff {
    Backoff::new(Duration::from_secs(5), MAX_BACKOFF)
}

/// Waits after a failed refresh: what a 429 asked for (at least a minute),
/// otherwise the next backoff step.
async fn wait_after(err: &FeedError, backoff: &mut Backoff) {
    if let FeedError::RateLimited(after) = err {
        let wait = after.unwrap_or(MIN_RATE_WAIT).clamp(MIN_RATE_WAIT, MAX_BACKOFF);
        tokio::time::sleep(wait).await;
    } else {
        backoff.wait().await;
    }
}

/// Turns a 429 answer into [`FeedError::RateLimited`], reading `Retry-After`
/// (seconds) when the source sends it.
fn check_rate(res: reqwest::Response) -> Result<reqwest::Response, FeedError> {
    if res.status() != reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Ok(res.error_for_status()?);
    }
    let after = res
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    Err(FeedError::RateLimited(after))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16, retry_after: Option<&str>) -> reqwest::Response {
        let mut res = http::Response::builder().status(status);
        if let Some(after) = retry_after {
            res = res.header("retry-after", after);
        }
        reqwest::Response::from(res.body("{}").unwrap_or_else(|e| panic!("{e}")))
    }

    #[test]
    fn a_429_becomes_rate_limited_with_its_wait() {
        assert!(check_rate(answer(200, None)).is_ok());
        assert!(matches!(
            check_rate(answer(429, Some("120"))),
            Err(FeedError::RateLimited(Some(d))) if d == Duration::from_secs(120)
        ));
        assert!(matches!(check_rate(answer(429, None)), Err(FeedError::RateLimited(None))));
        assert!(matches!(check_rate(answer(500, None)), Err(FeedError::Http(_))));
    }
}
