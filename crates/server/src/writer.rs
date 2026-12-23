//! Writes closed 1-minute candles to the database in batches.

use std::time::Duration;

use screeners_engine::StoredCandle;
use screeners_feeds::ErrorChain;
use screeners_store::Store;
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

const BATCH: usize = 1000;
const FLUSH_EVERY: Duration = Duration::from_secs(5);

pub async fn candle_writer(store: Store, mut rx: mpsc::Receiver<StoredCandle>) {
    let mut buf = Vec::with_capacity(BATCH);
    while let Some(first) = rx.recv().await {
        buf.push(first);
        let deadline = Instant::now() + FLUSH_EVERY;
        while buf.len() < BATCH {
            match timeout_at(deadline, rx.recv()).await {
                Ok(Some(candle)) => buf.push(candle),
                Ok(None) | Err(_) => break,
            }
        }
        match store.insert_candles(&buf).await {
            Ok(n) => tracing::debug!(rows = n, "stored candles"),
            Err(err) => {
                tracing::warn!(err = %ErrorChain(&err), rows = buf.len(), "storing candles failed")
            }
        }
        buf.clear();
    }
}
