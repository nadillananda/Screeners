//! The Crypto Fear & Greed Index from alternative.me, once an hour. The
//! index itself updates once a day. Its terms allow any use and welcome a
//! credit, which the app shows next to the number.

use std::time::Duration;

use screeners_core::{FearGreed, MarketEvent};
use serde::Deserialize;
use tokio::sync::mpsc;

use super::{OnRefresh, backoff, check_rate, wait_after};
use crate::{ErrorChain, FeedError, http_client};

pub const DEFAULT_URL: &str = "https://api.alternative.me/fng/";
const EVERY: Duration = Duration::from_secs(3600);

#[derive(Deserialize)]
struct Answer {
    data: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    value: String,
    value_classification: String,
    timestamp: String,
}

/// Refreshes until the engine goes away.
/// `on_refresh` sees each good value, to keep it across restarts.
pub async fn run(url: String, events: mpsc::Sender<MarketEvent>, on_refresh: Option<OnRefresh>) {
    let http = match http_client() {
        Ok(http) => http,
        Err(err) => {
            tracing::error!(err = %ErrorChain(&err), "fear and greed: no http client");
            return;
        }
    };
    let mut backoff = backoff();
    loop {
        let result = async {
            let res = http.get(&url).query(&[("limit", "2")]).send().await?;
            let answer: Answer = check_rate(res)?.json().await?;
            let index = parse(answer)
                .ok_or_else(|| FeedError::Parse("empty fear and greed answer".into()))?;
            let event = MarketEvent::FearGreed(index);
            if let Some(keep) = &on_refresh {
                keep(&event);
            }
            events.send(event).await?;
            Ok::<_, FeedError>(())
        }
        .await;
        match result {
            Ok(()) => {
                backoff.reset();
                tokio::time::sleep(EVERY).await;
            }
            Err(FeedError::Closed) => return,
            Err(err) => {
                tracing::warn!(err = %ErrorChain(&err), "fear and greed refresh failed");
                wait_after(&err, &mut backoff).await;
            }
        }
    }
}

/// Today's value, with yesterday's when the answer has it.
fn parse(answer: Answer) -> Option<FearGreed> {
    let mut entries = answer.data.into_iter();
    let today = entries.next()?;
    Some(FearGreed {
        value: today.value.parse().ok()?,
        label: today.value_classification,
        yesterday: entries.next().and_then(|e| e.value.parse().ok()),
        updated_at: today.timestamp.parse::<i64>().ok()? * 1000,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_today_and_yesterday() {
        let answer: Answer =
            serde_json::from_str(include_str!("../../tests/fixtures/fear_greed.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let index = parse(answer).unwrap_or_else(|| panic!("index"));
        assert_eq!(
            (index.value, index.label.as_str(), index.yesterday),
            (16, "Extreme Fear", Some(15))
        );
        assert_eq!(index.updated_at, 1_798_329_600_000);
    }
}
