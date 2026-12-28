//! Keeps the last numbers from CoinGecko and alternative.me in the
//! database, and hands them to the engine at start, so a restart shows
//! market caps at once even if the source is slow or refuses for a while.

use std::sync::Arc;

use screeners_core::{MarketEvent, OiSample};
use screeners_feeds::futures::OnSamples;
use screeners_feeds::info::OnRefresh;
use screeners_store::Store;
use time::OffsetDateTime;
use tokio::sync::mpsc;

const COINS: &str = "coingecko.coins";
const GLOBAL: &str = "coingecko.global";
const FEAR_GREED: &str = "alternative.fear_greed";
/// Older saved numbers are not worth showing.
const MAX_AGE: time::Duration = time::Duration::days(2);

/// Sends the saved numbers to the engine, skipping any that are too old.
pub async fn restore(store: &Store, events: &mpsc::Sender<MarketEvent>) {
    for key in [COINS, GLOBAL, FEAR_GREED] {
        let saved = match store.outside_data(key).await {
            Ok(Some(saved)) => saved,
            Ok(None) => continue,
            Err(err) => {
                tracing::warn!(%err, key, "reading saved outside data failed");
                continue;
            }
        };
        let (value, at) = saved;
        if OffsetDateTime::now_utc() - at > MAX_AGE {
            continue;
        }
        let event = match key {
            COINS => serde_json::from_value(value).map(MarketEvent::Coins),
            GLOBAL => serde_json::from_value(value).map(MarketEvent::Global),
            _ => serde_json::from_value(value).map(MarketEvent::FearGreed),
        };
        match event {
            Ok(event) => {
                if events.send(event).await.is_err() {
                    return;
                }
            }
            Err(err) => tracing::warn!(%err, key, "saved outside data no longer reads"),
        }
    }
}

/// Saves each good refresh in the background.
pub fn keeper(store: Store) -> OnRefresh {
    Arc::new(move |event: &MarketEvent| {
        let (key, value) = match event {
            MarketEvent::Coins(list) => (COINS, serde_json::to_value(list)),
            MarketEvent::Global(numbers) => (GLOBAL, serde_json::to_value(numbers)),
            MarketEvent::FearGreed(index) => (FEAR_GREED, serde_json::to_value(index)),
            _ => return,
        };
        let Ok(value) = value else { return };
        let store = store.clone();
        tokio::spawn(async move {
            if let Err(err) = store.save_outside_data(key, &value).await {
                tracing::warn!(%err, key, "saving outside data failed");
            }
        });
    })
}

/// The last day of open interest, so the 24h change shows after a restart.
pub async fn open_interest_history(store: &Store) -> Vec<OiSample> {
    let since = (OffsetDateTime::now_utc().unix_timestamp() - 25 * 3600) * 1000;
    store.open_interest_since(since).await.unwrap_or_else(|err| {
        tracing::warn!(%err, "reading open interest history failed");
        Vec::new()
    })
}

/// Stores each set of open interest samples in the background.
pub fn open_interest_keeper(store: Store) -> OnSamples {
    Arc::new(move |samples: Vec<OiSample>| {
        let store = store.clone();
        tokio::spawn(async move {
            if let Err(err) = store.save_open_interest(&samples).await {
                tracing::warn!(%err, "saving open interest failed");
            }
        });
    })
}
