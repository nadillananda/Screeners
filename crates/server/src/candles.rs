//! Chart history with a short-lived cache, so many people opening the same
//! chart cost one upstream request instead of hundreds.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use screeners_core::{Candle, Interval};
use screeners_feeds::FeedError;
use screeners_feeds::binance::BinanceRest;
use tokio::sync::Semaphore;

/// The newest page changes with every trade; older pages almost never do.
const LIVE_TTL: Duration = Duration::from_secs(3);
const HISTORY_TTL: Duration = Duration::from_secs(600);
const MAX_ENTRIES: usize = 512;
/// Parallel requests to the exchange, on top of the per-IP API limit.
const MAX_IN_FLIGHT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    native: String,
    interval: Interval,
    limit: u16,
    end: Option<i64>,
}

struct Entry {
    stored: Instant,
    candles: Arc<Vec<Candle>>,
}

pub struct CandleService {
    rest: BinanceRest,
    cache: Mutex<HashMap<Key, Entry>>,
    permits: Semaphore,
}

impl CandleService {
    pub fn new(rest: BinanceRest) -> Self {
        Self { rest, cache: Mutex::new(HashMap::new()), permits: Semaphore::new(MAX_IN_FLIGHT) }
    }

    pub async fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end: Option<i64>,
    ) -> Result<Arc<Vec<Candle>>, FeedError> {
        let key = Key { native: native.to_string(), interval, limit, end };
        if let Some(hit) = self.lookup(&key) {
            return Ok(hit);
        }
        let _permit = self.permits.acquire().await.map_err(|_| FeedError::Closed)?;
        // Someone else may have filled it while we waited for a permit.
        if let Some(hit) = self.lookup(&key) {
            return Ok(hit);
        }
        let candles = Arc::new(self.rest.candles(native, interval, limit, end).await?);
        self.store(key, Arc::clone(&candles));
        Ok(candles)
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
        if cache.len() >= MAX_ENTRIES {
            // Still full of fresh entries: drop the oldest one.
            if let Some(oldest) = cache.iter().min_by_key(|(_, e)| e.stored).map(|(k, _)| k.clone())
            {
                cache.remove(&oldest);
            }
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

    fn service() -> CandleService {
        CandleService::new(BinanceRest::new("http://127.0.0.1:9").unwrap_or_else(|_| panic!()))
    }

    fn key(end: Option<i64>) -> Key {
        Key { native: "BTCUSDT".into(), interval: Interval::H1, limit: 10, end }
    }

    #[test]
    fn serves_from_cache_within_ttl() {
        let svc = service();
        svc.store(key(None), Arc::new(vec![]));
        assert!(svc.lookup(&key(None)).is_some());
        assert!(svc.lookup(&key(Some(5))).is_none());
    }

    #[test]
    fn evicts_when_full() {
        let svc = service();
        for i in 0..=MAX_ENTRIES {
            svc.store(key(Some(i as i64)), Arc::new(vec![]));
        }
        let len = svc.cache.lock().map(|c| c.len()).unwrap_or_default();
        assert_eq!(len, MAX_ENTRIES);
    }
}
