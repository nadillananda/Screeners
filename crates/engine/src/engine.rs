use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use screeners_core::{
    Candle, Exchange, Interval, MarketEvent, MarketSummary, Pair, Row, summarize,
};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, MissedTickBehavior};

use crate::state::PairState;

#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// How often to publish a snapshot when something changed.
    pub publish_every: Duration,
    /// Timeframe the table indicators use. Candles on other timeframes are
    /// not folded into indicators.
    pub interval: Interval,
    /// Closed candles on this timeframe go to the candle sink, if one is set.
    pub store_interval: Interval,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            publish_every: Duration::from_millis(250),
            interval: Interval::H1,
            store_interval: Interval::M1,
        }
    }
}

/// How long to hold back the first snapshot while it would still be empty.
/// Clients connecting during startup then wait for real rows instead of
/// showing an empty table that blames their filters.
const FIRST_ROWS_WAIT: Duration = Duration::from_secs(30);

/// A closed candle on its way to storage: pair id and candle.
pub type StoredCandle = (String, Candle);

/// Rows of one snapshot, with each row's position by id.
#[derive(Debug, Default)]
pub struct Rows {
    pub list: Vec<Row>,
    pub index: HashMap<String, usize>,
}

impl Rows {
    pub fn new(list: Vec<Row>) -> Self {
        let index = list.iter().enumerate().map(|(i, r)| (r.id.clone(), i)).collect();
        Self { list, index }
    }

    pub fn get(&self, id: &str) -> Option<&Row> {
        self.index.get(id).and_then(|&i| self.list.get(i))
    }
}

impl std::ops::Deref for Rows {
    type Target = [Row];
    fn deref(&self) -> &[Row] {
        &self.list
    }
}

impl From<Vec<Row>> for Rows {
    fn from(list: Vec<Row>) -> Self {
        Self::new(list)
    }
}

/// Immutable view of every pair at one point in time.
#[derive(Debug, Default)]
pub struct Snapshot {
    /// Increases by one with every published snapshot.
    pub seq: u64,
    pub rows: Arc<Rows>,
    /// The rows of snapshot `seq - 1`. A client that saw that one gets only
    /// what changed since; shared, so no client keeps its own copy.
    pub prev: Option<Arc<Rows>>,
    /// Exchanges whose feed is currently connected.
    pub connected: Vec<Exchange>,
    /// Every listed pair by id, including ones without a ticker yet. Shared
    /// between snapshots and only rebuilt when a listing arrives.
    pub pairs: Arc<HashMap<String, Pair>>,
    pub summary: MarketSummary,
}

pub struct Engine {
    cfg: EngineConfig,
    pairs: HashMap<String, PairState>,
    directory: Arc<HashMap<String, Pair>>,
    connected: Vec<Exchange>,
    seq: u64,
    dirty: bool,
    started: Instant,
    last_rows: Option<Arc<Rows>>,
    tx: watch::Sender<Arc<Snapshot>>,
    sink: Option<mpsc::Sender<StoredCandle>>,
}

impl Engine {
    pub fn new(cfg: EngineConfig) -> (Self, watch::Receiver<Arc<Snapshot>>) {
        let (tx, rx) = watch::channel(Arc::new(Snapshot::default()));
        let engine = Self {
            cfg,
            pairs: HashMap::new(),
            directory: Arc::default(),
            connected: Vec::new(),
            seq: 0,
            dirty: false,
            started: Instant::now(),
            last_rows: None,
            tx,
            sink: None,
        };
        (engine, rx)
    }

    /// Sends closed candles on `store_interval` to `sink`. When the sink is
    /// full, candles are dropped rather than slowing the engine down.
    pub fn with_candle_sink(mut self, sink: mpsc::Sender<StoredCandle>) -> Self {
        self.sink = Some(sink);
        self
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
                let mut directory = (*self.directory).clone();
                for pair in pairs {
                    directory.insert(pair.id(), pair.clone());
                    self.pairs.entry(pair.id()).or_insert_with(|| PairState::new(pair));
                }
                self.directory = Arc::new(directory);
            }
            MarketEvent::Ticker { pair_id, ticker } => {
                if let Some(state) = self.pairs.get_mut(&pair_id) {
                    state.on_ticker(ticker);
                }
            }
            MarketEvent::Candle { pair_id, interval, candle, closed } => {
                if closed
                    && interval == self.cfg.store_interval
                    && let Some(sink) = &self.sink
                    && sink.try_send((pair_id.clone(), candle)).is_err()
                {
                    tracing::debug!("candle sink full, dropping a candle");
                }
                if interval == self.cfg.interval
                    && let Some(state) = self.pairs.get_mut(&pair_id)
                {
                    state.on_candle(candle, closed, now_millis());
                }
            }
            MarketEvent::Backfill { pair_id, interval, candles } => {
                if interval == self.cfg.interval
                    && let Some(state) = self.pairs.get_mut(&pair_id)
                {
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
        let rows: Vec<Row> = self.pairs.values().filter_map(|p| p.row(&self.connected)).collect();
        if self.seq == 0 && rows.is_empty() && self.started.elapsed() < FIRST_ROWS_WAIT {
            // Still dirty, so the next tick tries again.
            return;
        }
        self.dirty = false;
        self.seq += 1;
        let rows = Arc::new(Rows::new(rows));
        let prev = self.last_rows.replace(Arc::clone(&rows));
        let snapshot = Snapshot {
            seq: self.seq,
            summary: summarize(&rows),
            rows,
            prev,
            connected: self.connected.clone(),
            pairs: Arc::clone(&self.directory),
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
            price_decimals: Some(2),
        };
        let pair_id = pair.id();
        tx.send(MarketEvent::Listing(vec![pair])).await.ok();
        tx.send(MarketEvent::Status { exchange: Exchange::Binance, connected: true }).await.ok();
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
        assert!(snap.pairs.contains_key("binance:ETH-USDT"));
        assert_eq!(snap.summary.gainers, 1);

        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(!rx.has_changed().unwrap_or(true), "no events, no new snapshot");

        drop(tx);
        handle.await.ok();
    }

    #[tokio::test(start_paused = true)]
    async fn holds_back_an_empty_first_snapshot() {
        let (engine, mut rx) = Engine::new(EngineConfig::default());
        let (tx, events) = mpsc::channel(16);
        let handle = tokio::spawn(engine.run(events));
        let pair = Pair {
            exchange: Exchange::Binance,
            base: "ETH".into(),
            quote: "USDT".into(),
            native: "ETHUSDT".into(),
            price_decimals: None,
        };
        // Listed and connected, but no ticker yet: nothing to show.
        tx.send(MarketEvent::Listing(vec![pair])).await.ok();
        tx.send(MarketEvent::Status { exchange: Exchange::Binance, connected: true }).await.ok();
        tokio::time::advance(Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        assert!(!rx.has_changed().unwrap_or(true), "no empty table while feeds start");

        // After the wait an empty table is better than none.
        tokio::time::advance(FIRST_ROWS_WAIT).await;
        rx.changed().await.ok();
        let snap = rx.borrow_and_update().clone();
        assert_eq!((snap.seq, snap.rows.len()), (1, 0));

        drop(tx);
        handle.await.ok();
    }
}
