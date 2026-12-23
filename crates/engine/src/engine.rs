use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use screeners_core::{Exchange, MarketEvent, Row};
use tokio::sync::{mpsc, watch};
use tokio::time::MissedTickBehavior;

use crate::state::PairState;

#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// How often to publish a snapshot when something changed.
    pub publish_every: Duration,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self { publish_every: Duration::from_millis(250) }
    }
}

/// Immutable view of every pair at one point in time.
#[derive(Debug, Default)]
pub struct Snapshot {
    /// Increases by one with every published snapshot.
    pub seq: u64,
    pub rows: Vec<Row>,
    /// Exchanges whose feed is currently connected.
    pub connected: Vec<Exchange>,
}

pub struct Engine {
    cfg: EngineConfig,
    pairs: HashMap<String, PairState>,
    connected: Vec<Exchange>,
    seq: u64,
    dirty: bool,
    tx: watch::Sender<Arc<Snapshot>>,
}

impl Engine {
    pub fn new(cfg: EngineConfig) -> (Self, watch::Receiver<Arc<Snapshot>>) {
        let (tx, rx) = watch::channel(Arc::new(Snapshot::default()));
        let engine =
            Self { cfg, pairs: HashMap::new(), connected: Vec::new(), seq: 0, dirty: false, tx };
        (engine, rx)
    }

    /// Runs until every event sender is dropped.
    pub async fn run(mut self, mut events: mpsc::Receiver<MarketEvent>) {
        let mut tick = tokio::time::interval(self.cfg.publish_every);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        // `interval` fires right away by default. Wait one period instead so
        // the first snapshot is not taken halfway through the opening burst.
        tick.reset();
        loop {
            tokio::select! {
                event = events.recv() => match event {
                    Some(event) => self.apply(event),
                    None => break,
                },
                _ = tick.tick() => self.publish(),
            }
        }
        tracing::info!("engine stopped: all feeds closed");
    }

    pub fn apply(&mut self, event: MarketEvent) {
        match event {
            MarketEvent::Listing(pairs) => {
                for pair in pairs {
                    self.pairs.entry(pair.id()).or_insert_with(|| PairState::new(pair));
                }
            }
            MarketEvent::Ticker { pair_id, ticker } => {
                if let Some(state) = self.pairs.get_mut(&pair_id) {
                    state.on_ticker(ticker);
                }
            }
            MarketEvent::Candle { pair_id, candle, closed } => {
                if let Some(state) = self.pairs.get_mut(&pair_id) {
                    state.on_candle(candle, closed, now_millis());
                }
            }
            MarketEvent::Backfill { pair_id, candles } => {
                if let Some(state) = self.pairs.get_mut(&pair_id) {
                    state.on_backfill(&candles);
                }
            }
            MarketEvent::Status { exchange, connected } => {
                self.connected.retain(|e| *e != exchange);
                if connected {
                    self.connected.push(exchange);
                }
                tracing::info!(%exchange, connected, "feed status changed");
            }
        }
        self.dirty = true;
    }

    fn publish(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.seq += 1;
        let snapshot = Snapshot {
            seq: self.seq,
            rows: self.pairs.values().filter_map(|p| p.row(&self.connected)).collect(),
            connected: self.connected.clone(),
        };
        // `send_replace` never fails, even with no receivers.
        self.tx.send_replace(Arc::new(snapshot));
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use screeners_core::{Pair, Ticker};

    #[tokio::test(start_paused = true)]
    async fn publishes_only_when_changed() {
        let (engine, mut rx) = Engine::new(EngineConfig::default());
        let (tx, events) = mpsc::channel(16);
        let handle = tokio::spawn(engine.run(events));

        let pair = Pair {
            exchange: Exchange::Binance,
            base: "ETH".into(),
            quote: "USDT".into(),
            native: "ETHUSDT".into(),
        };
        let pair_id = pair.id();
        tx.send(MarketEvent::Listing(vec![pair])).await.ok();
        tx.send(MarketEvent::Ticker {
            pair_id,
            ticker: Ticker {
                last: 2.0,
                open_24h: 1.0,
                high_24h: 2.0,
                low_24h: 1.0,
                base_volume_24h: 1.0,
                quote_volume_24h: 2.0,
                event_time: 1,
            },
        })
        .await
        .ok();

        rx.changed().await.ok();
        let snap = rx.borrow_and_update().clone();
        assert_eq!(snap.seq, 1);
        assert_eq!(snap.rows.len(), 1);

        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(!rx.has_changed().unwrap_or(true), "no events, no new snapshot");

        drop(tx);
        handle.await.ok();
    }
}
