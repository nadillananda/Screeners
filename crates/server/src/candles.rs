//! Chart data: history with a short-lived cache, and live candles through
//! one shared stream per exchange.
//!
//! History comes from the exchange first. When the exchange fails, or has
//! nothing that far back (Kraken keeps only 720 bars), our own stored
//! candles fill in.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use screeners_core::{Candle, Exchange, Interval, Pair};
use screeners_feeds::hub::{KlineHub, KlineWatch};
use screeners_feeds::{ErrorChain, FeedError, Venue};
use screeners_store::Store;
use tokio::sync::Semaphore;

/// The newest page changes with every trade; older pages almost never do.
const LIVE_TTL: Duration = Duration::from_secs(3);
const HISTORY_TTL: Duration = Duration::from_secs(600);
const MAX_ENTRIES: usize = 512;
/// Parallel requests to exchanges, on top of the per-IP API limit.
const MAX_IN_FLIGHT: usize = 8;
/// Distinct live chart streams per exchange.
const MAX_CHART_STREAMS: usize = 300;

#[derive(Debug, thiserror::Error)]
pub enum ChartError {
    #[error("no adapter for this exchange")]
    Unsupported,
    #[error("market data source failed")]
    Upstream(#[from] FeedError),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    exchange: Exchange,
    native: String,
    interval: Interval,
    limit: u16,
    end: Option<i64>,
}

struct Entry {
    stored: Instant,
    candles: Arc<Vec<Candle>>,
}

pub struct Charts {
    venues: HashMap<Exchange, Venue>,
    hubs: HashMap<Exchange, KlineHub>,
    store: Option<Store>,
    cache: Mutex<HashMap<Key, Entry>>,
    permits: Semaphore,
}

impl Charts {
    pub fn new(venues: &[Venue], store: Option<Store>) -> Self {
        Self {
            venues: venues.iter().map(|v| (v.exchange(), v.clone())).collect(),
            hubs: venues
                .iter()
                .map(|v| (v.exchange(), KlineHub::spawn(v.kline_protocol(), MAX_CHART_STREAMS)))
                .collect(),
            store,
            cache: Mutex::new(HashMap::new()),
            permits: Semaphore::new(MAX_IN_FLIGHT),
        }
    }

    pub async fn candles(
        &self,
        pair: &Pair,
        interval: Interval,
        limit: u16,
        end: Option<i64>,
    ) -> Result<Arc<Vec<Candle>>, ChartError> {
        let venue = self.venues.get(&pair.exchange).ok_or(ChartError::Unsupported)?;
        let key =
            Key { exchange: pair.exchange, native: pair.native.clone(), interval, limit, end };
        if let Some(hit) = self.lookup(&key) {
            return Ok(hit);
        }
        let _permit = self.permits.acquire().await.map_err(|_| FeedError::Closed)?;
        // Someone else may have filled it while we waited for a permit.
        if let Some(hit) = self.lookup(&key) {
            return Ok(hit);
        }
        let asked_at = time::OffsetDateTime::now_utc().unix_timestamp() * 1000;
        let fetched = venue.candles(&pair.native, interval, limit, end).await;
        // Exchanges whose live bars are built from trades (Coinbase) start
        // the open bar from the newest REST candle.
        if let (None, Ok(candles), Some(hub)) = (end, &fetched, self.hubs.get(&pair.exchange))
            && let Some(last) = candles.last()
        {
            hub.seed(&pair.native, interval, *last, asked_at);
        }
        let candles = match fetched {
            Ok(candles) if !candles.is_empty() => candles,
            other => match self.stored(pair, interval, limit, end).await {
                Some(stored) => stored,
                None => other?,
            },
        };
        let candles = Arc::new(candles);
        self.store(key, Arc::clone(&candles));
        Ok(candles)
    }

    pub async fn watch(&self, pair: &Pair, interval: Interval) -> Option<KlineWatch> {
        self.hubs.get(&pair.exchange)?.watch(&pair.native, interval).await
    }

    async fn stored(
        &self,
        pair: &Pair,
        interval: Interval,
        limit: u16,
        end: Option<i64>,
    ) -> Option<Vec<Candle>> {
        let store = self.store.as_ref()?;
        match store.candles(&pair.id(), interval, limit, end).await {
            Ok(rows) if !rows.is_empty() => Some(rows),
            Ok(_) => None,
            Err(err) => {
                tracing::warn!(err = %ErrorChain(&err), "stored candle read failed");
                None
            }
        }
    }

    fn lookup(&self, key: &Key) -> Option<Arc<Vec<Candle>>> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache.get(key).filter(|e| e.stored.elapsed() < ttl(key)).map(|e| Arc::clone(&e.candles))
    }

    fn store(&self, key: Key, candles: Arc<Vec<Candle>>) {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if cache.len() >= MAX_ENTRIES {
            cache.retain(|k, e| e.stored.elapsed() < ttl(k));
        }
        if cache.len() >= MAX_ENTRIES
            && let Some(oldest) = cache.iter().min_by_key(|(_, e)| e.stored).map(|(k, _)| k.clone())
        {
            cache.remove(&oldest);
        }
        cache.insert(key, Entry { stored: Instant::now(), candles });
    }
}

fn ttl(key: &Key) -> Duration {
    if key.end.is_some() { HISTORY_TTL } else { LIVE_TTL }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charts() -> Charts {
        Charts {
            venues: HashMap::new(),
            hubs: HashMap::new(),
            store: None,
            cache: Mutex::new(HashMap::new()),
            permits: Semaphore::new(1),
        }
    }

    fn key(end: Option<i64>) -> Key {
        Key {
            exchange: Exchange::Binance,
            native: "BTCUSDT".into(),
            interval: Interval::H1,
            limit: 10,
            end,
        }
    }

    #[test]
    fn serves_from_cache_within_ttl() {
        let c = charts();
        c.store(key(None), Arc::new(vec![]));
        assert!(c.lookup(&key(None)).is_some());
        assert!(c.lookup(&key(Some(5))).is_none());
    }

    #[test]
    fn evicts_when_full() {
        let c = charts();
        for i in 0..=MAX_ENTRIES {
            c.store(key(Some(i as i64)), Arc::new(vec![]));
        }
        let len = c.cache.lock().map(|m| m.len()).unwrap_or_default();
        assert_eq!(len, MAX_ENTRIES);
    }

    #[tokio::test]
    async fn unknown_exchanges_are_unsupported() {
        let pair = Pair {
            exchange: Exchange::Kraken,
            base: "BTC".into(),
            quote: "USD".into(),
            native: "BTC/USD".into(),
            price_decimals: None,
        };
        assert!(matches!(
            charts().candles(&pair, Interval::H1, 10, None).await,
            Err(ChartError::Unsupported)
        ));
    }
}
