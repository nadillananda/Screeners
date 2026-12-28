use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use screeners_core::{
    Candle, CoinInfo, Exchange, FearGreed, GlobalNumbers, Interval, MarketEvent, MarketSummary,
    Pair, Row, by_coin, summarize,
};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, MissedTickBehavior};

use screeners_core::metrics::METRICS;

use crate::state::{Outside, PairState};

#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// How often to publish a snapshot when something changed.
    pub publish_every: Duration,
    /// Timeframe the main table indicators use. 1m, 15m, 4h and 1d candles
    /// feed the other columns.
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
    /// One row per coin (see `screeners_core::by_coin`), for screens that
    /// ask for it, built once here for every client.
    pub by_coin: Arc<Rows>,
    pub prev_by_coin: Option<Arc<Rows>>,
    /// Market cap and supply by coin symbol, from the last coin list.
    pub coin_info: Arc<HashMap<String, CoinInfo>>,
    /// Exchanges whose feed is currently connected.
    pub connected: Vec<Exchange>,
    /// Every listed pair by id, including ones without a ticker yet. Shared
    /// between snapshots and only rebuilt when a listing arrives.
    pub pairs: Arc<HashMap<String, Pair>>,
    pub summary: MarketSummary,
    /// When this snapshot was published, for the send-delay metric.
    pub built_at: Option<std::time::Instant>,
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
    last_by_coin: Option<Arc<Rows>>,
    coin_info: Arc<HashMap<String, CoinInfo>>,
    outside: Outside,
    global: Option<GlobalNumbers>,
    fear_greed: Option<FearGreed>,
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
            last_by_coin: None,
            coin_info: Arc::default(),
            outside: Outside::default(),
            global: None,
            fear_greed: None,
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
                    let main = self.cfg.interval;
                    self.pairs.entry(pair.id()).or_insert_with(|| PairState::new(pair, main));
                }
                self.directory = Arc::new(directory);
            }
            MarketEvent::Ticker { pair_id, ticker } => {
                if let Some(state) = self.pairs.get_mut(&pair_id) {
                    // Exchanges that poll send no event time.
                    if ticker.event_time > 0 {
                        METRICS
                            .set_feed_delay(state.pair.exchange, now_millis() - ticker.event_time);
                    }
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
                if let Some(state) = self.pairs.get_mut(&pair_id) {
                    state.on_candle(interval, candle, closed, now_millis());
                }
            }
            MarketEvent::Backfill { pair_id, interval, candles } => {
                if let Some(state) = self.pairs.get_mut(&pair_id) {
                    state.on_backfill(interval, &candles);
                }
            }
            MarketEvent::Coins(list) => {
                self.coin_info =
                    Arc::new(list.into_iter().map(|c| (c.symbol.clone(), c)).collect());
                self.outside.coins = (*self.coin_info).clone();
            }
            MarketEvent::Futures(list) => {
                self.outside.futures = list.into_iter().map(|f| (f.base.clone(), f)).collect();
            }
            MarketEvent::Global(numbers) => self.global = Some(numbers),
            MarketEvent::FearGreed(index) => self.fear_greed = Some(index),
            MarketEvent::Status { exchange, connected } => {
                if !connected && self.connected.contains(&exchange) {
                    METRICS.feed_disconnected(exchange);
                }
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
        let started = std::time::Instant::now();
        let now = now_millis();
        let rows: Vec<Row> = self
            .pairs
            .values()
            .filter_map(|p| p.row(&self.connected, now, &self.outside))
            .collect();
        if self.seq == 0 && rows.is_empty() && self.started.elapsed() < FIRST_ROWS_WAIT {
            // Still dirty, so the next tick tries again.
            return;
        }
        self.dirty = false;
        self.seq += 1;
        let mut rows = rows;
        if let Some(prev) = &self.last_rows {
            stamp_changes(&mut rows, prev, now);
        }
        let mut grouped = by_coin(&rows);
        if let Some(prev) = &self.last_by_coin {
            stamp_changes(&mut grouped, prev, now);
        }
        let rows = Arc::new(Rows::new(rows));
        let prev = self.last_rows.replace(Arc::clone(&rows));
        let grouped = Arc::new(Rows::new(grouped));
        let prev_by_coin = self.last_by_coin.replace(Arc::clone(&grouped));
        let mut summary = summarize(&rows);
        summary.global.clone_from(&self.global);
        summary.fear_greed.clone_from(&self.fear_greed);
        let snapshot = Snapshot {
            seq: self.seq,
            summary,
            rows,
            prev,
            by_coin: grouped,
            prev_by_coin,
            coin_info: Arc::clone(&self.coin_info),
            connected: self.connected.clone(),
            pairs: Arc::clone(&self.directory),
            built_at: Some(std::time::Instant::now()),
        };
        METRICS.snapshot_build.observe(started.elapsed().as_secs_f64());
        METRICS.snapshots.fetch_add(1, Ordering::Relaxed);
        METRICS.snapshot_rows.store(snapshot.rows.len() as i64, Ordering::Relaxed);
        // `send_replace` never fails, even with no receivers.
        self.tx.send_replace(Arc::new(snapshot));
    }
}

/// Values can change with no new market event: a REST refresh of a slower
/// timeframe, a change window moving past a bar, or a candle whose time
/// trails the exchange's ticker clock. Views send a row only when its update
/// time moves, and then only what changed since the last snapshot, so a
/// change they skipped would never reach the client. Moving the update time
/// whenever a value differs from the last snapshot keeps that exact.
fn stamp_changes(rows: &mut [Row], prev: &Rows, now: i64) {
    for row in rows {
        let Some(before) = prev.get(&row.id) else { continue };
        let own = row.updated_at;
        row.updated_at = before.updated_at;
        let changed = row != before;
        row.updated_at =
            if changed && own <= before.updated_at { now.max(before.updated_at + 1) } else { own };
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

    #[test]
    fn a_value_change_without_an_event_moves_the_update_time() {
        let row = |rsi: f64, updated_at: i64| Row {
            id: "binance:ETH-USDT".into(),
            exchange: Exchange::Binance,
            base: "ETH".into(),
            quote: "USDT".into(),
            price: 2.0,
            price_decimals: None,
            change_24h_pct: 0.0,
            quote_volume_24h: 1.0,
            rsi14: None,
            ema20_dist_pct: None,
            ema50_dist_pct: None,
            atr14_pct: None,
            rel_volume: None,
            change_1h_pct: None,
            change_4h_pct: None,
            change_7d_pct: None,
            change_30d_pct: None,
            rsi14_15m: Some(rsi),
            rsi14_4h: None,
            rsi14_1d: None,
            ema50_1d_dist_pct: None,
            ema200_1d_dist_pct: None,
            buy_share_1h: None,
            buy_share_24h: None,
            market_cap: None,
            market_cap_rank: None,
            markets: None,
            price_gap_pct: None,
            funding_8h_pct: None,
            open_interest_usd: None,
            oi_change_24h_pct: None,
            stale: false,
            updated_at,
        };
        let prev = Rows::new(vec![row(40.0, 100)]);
        // Same values: the time stays.
        let mut same = vec![row(40.0, 100)];
        stamp_changes(&mut same, &prev, 5_000);
        assert_eq!(same[0].updated_at, 100);
        // A refresh changed RSI but no event moved the time: it moves now.
        let mut refreshed = vec![row(45.0, 100)];
        stamp_changes(&mut refreshed, &prev, 5_000);
        assert_eq!(refreshed[0].updated_at, 5_000);
        // A newer event time is kept as it is.
        let mut ticked = vec![row(45.0, 200)];
        stamp_changes(&mut ticked, &prev, 5_000);
        assert_eq!(ticked[0].updated_at, 200);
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
