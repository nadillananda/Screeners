//! The part of every spot feed that does not depend on the exchange.
//!
//! An exchange implements [`SpotApi`]; [`run`] then:
//! 1. loads its pairs and sends a `Listing`,
//! 2. loads all tickers once, sends them, and picks the top pairs by quote
//!    volume,
//! 3. follows a live candle stream for each top pair through a
//!    [`KlineHub`], loading history first so live bars never arrive before
//!    the bars they build on, on the table timeframe and on 1 minute,
//! 4. loads more timeframes over REST and refreshes each one after its bar
//!    closes, so they cost no extra streams,
//! 5. keeps tickers fresh, by polling unless the exchange has a stream.
//!
//! REST calls to one exchange are spaced out by [`SpotApi::rest_gap`].

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use screeners_core::{Candle, Exchange, Interval, MarketEvent, Pair, Ticker};
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::sync::{Mutex, Semaphore, broadcast::error::RecvError, mpsc, watch};
use tokio::time::Instant;

use crate::hub::{HubEvent, KlineHub, StreamProtocol};
use crate::{Backoff, ErrorChain, FeedError, now_ms};

/// Parallel history requests while starting up.
const BACKFILL_CONCURRENCY: usize = 6;
/// How often polled tickers refresh.
const POLL_EVERY: Duration = Duration::from_secs(2);
/// Failed polls in a row before the feed counts as down.
const POLL_FAILURES_DOWN: u32 = 3;

#[derive(Debug, Clone)]
pub struct SpotConfig {
    /// Quote assets to track, e.g. `USDT`, `USDC`, `USD`.
    pub quotes: Vec<String>,
    /// How many pairs (by 24h quote volume) get candles and indicators.
    pub top_n: usize,
    /// Timeframe for table indicators.
    pub interval: Interval,
    /// Closed candles to load per pair on connect.
    pub backfill: u16,
    /// Also follow 1-minute bars, loading this many first. They give the
    /// 1-hour change and buy share, and go to storage when it is on.
    pub minute_backfill: Option<u16>,
    /// More timeframes, loaded over REST (timeframe, bars) and refreshed
    /// after each bar closes. The table's RSI on 15m, 4h and 1d use these.
    pub polled: Vec<(Interval, u16)>,
}

impl Default for SpotConfig {
    fn default() -> Self {
        Self {
            quotes: vec!["USDT".into(), "USDC".into(), "USD".into()],
            top_n: 200,
            interval: Interval::H1,
            backfill: 200,
            // 62 closed bars plus the open one: a bar that closed an hour ago
            // is there from the first second, for the 1-hour change.
            minute_backfill: Some(63),
            polled: vec![(Interval::M15, 200), (Interval::H4, 200), (Interval::D1, 365)],
        }
    }
}

pub trait SpotApi: Send + Sync + Sized + 'static {
    fn exchange(&self) -> Exchange;

    /// Tradable spot pairs whose quote asset is in `quotes`.
    fn pairs(&self, quotes: &[String])
    -> impl Future<Output = Result<Vec<Pair>, FeedError>> + Send;

    /// 24h tickers for every pair, as (native symbol, ticker).
    fn tickers(&self) -> impl Future<Output = Result<Vec<(String, Ticker)>, FeedError>> + Send;

    /// Up to `limit` candles, oldest first, ending at `end_ms` (inclusive)
    /// or now. Without an end, the last candle is usually still open.
    fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> impl Future<Output = Result<Vec<Candle>, FeedError>> + Send;

    /// How to follow live candles on this exchange.
    fn kline_protocol(&self) -> Arc<dyn StreamProtocol>;

    /// Least time between two REST calls, to stay under half of the
    /// exchange's published limit.
    fn rest_gap(&self) -> Duration {
        Duration::from_millis(50)
    }

    /// Sends ticker updates until `events` closes. The default polls
    /// [`SpotApi::tickers`]; exchanges with a ticker stream override it.
    fn stream_tickers(
        self: Arc<Self>,
        ids: Arc<HashMap<String, String>>,
        events: mpsc::Sender<MarketEvent>,
    ) -> impl Future<Output = ()> + Send {
        poll_tickers(self, ids, events)
    }
}

/// Runs a feed until the engine goes away. Network errors are retried with
/// backoff inside; they never end the feed.
pub async fn run<A: SpotApi>(api: Arc<A>, cfg: SpotConfig, events: mpsc::Sender<MarketEvent>) {
    let exchange = api.exchange();
    let mut backoff = Backoff::default();
    let (ids, top) = loop {
        match bootstrap(&*api, &cfg, &events).await {
            Ok(found) => break found,
            Err(FeedError::Closed) => return,
            Err(err) => {
                tracing::warn!(%exchange, err = %ErrorChain(&err), "bootstrap failed, retrying");
                backoff.wait().await;
            }
        }
    };
    tracing::info!(%exchange, pairs = ids.len(), followed = top.len(), "feed ready");

    let hub = KlineHub::spawn(api.kline_protocol(), top.len() * 2 + 8);
    let permits = Arc::new(Semaphore::new(BACKFILL_CONCURRENCY));
    let pacer = Arc::new(Pacer::new(api.rest_gap()));
    let minute = cfg.minute_backfill.filter(|_| cfg.interval != Interval::M1);
    let gate = Gate::new(top.len() * if minute.is_some() { 2 } else { 1 });
    for (native, pair_id) in &top {
        let follow_one = |interval, backfill| Follow {
            api: Arc::clone(&api),
            hub: hub.clone(),
            permits: Arc::clone(&permits),
            pacer: Arc::clone(&pacer),
            native: native.clone(),
            pair_id: pair_id.clone(),
            interval,
            backfill,
            gate: Some(Arc::clone(&gate)),
            events: events.clone(),
        };
        tokio::spawn(follow_one(cfg.interval, Some(cfg.backfill)).run());
        if let Some(bars) = minute {
            tokio::spawn(follow_one(Interval::M1, Some(bars)).run());
        }
        for &(interval, bars) in cfg.polled.iter().filter(|(i, _)| *i != cfg.interval) {
            let poll = Poll {
                api: Arc::clone(&api),
                permits: Arc::clone(&permits),
                pacer: Arc::clone(&pacer),
                native: native.clone(),
                pair_id: pair_id.clone(),
                interval,
                bars,
                gate: Arc::clone(&gate),
                events: events.clone(),
            };
            tokio::spawn(poll.run());
        }
    }

    api.stream_tickers(Arc::new(ids), events).await;
}

type Bootstrapped = (HashMap<String, String>, Vec<(String, String)>);

async fn bootstrap<A: SpotApi>(
    api: &A,
    cfg: &SpotConfig,
    events: &mpsc::Sender<MarketEvent>,
) -> Result<Bootstrapped, FeedError> {
    let pairs = api.pairs(&cfg.quotes).await?;
    let ids: HashMap<String, String> = pairs.iter().map(|p| (p.native.clone(), p.id())).collect();
    events.send(MarketEvent::Listing(pairs)).await?;

    let mut tickers = api.tickers().await?;
    tickers.retain(|(native, _)| ids.contains_key(native));
    tickers.sort_by(|a, b| b.1.quote_volume_24h.total_cmp(&a.1.quote_volume_24h));
    let top = tickers
        .iter()
        .take(cfg.top_n)
        .filter_map(|(native, _)| ids.get(native).map(|id| (native.clone(), id.clone())))
        .collect();
    for (native, ticker) in tickers {
        if let Some(pair_id) = ids.get(&native) {
            events.send(MarketEvent::Ticker { pair_id: pair_id.clone(), ticker }).await?;
        }
    }
    Ok((ids, top))
}

/// Opens once every followed stream has loaded its history, so at startup
/// the slower timeframes do not queue ahead of the main columns.
struct Gate {
    left: AtomicUsize,
    open: watch::Sender<bool>,
}

/// Longest the slower timeframes wait for the gate, in case a history load
/// never finishes.
const GATE_TIMEOUT: Duration = Duration::from_secs(90);

impl Gate {
    fn new(streams: usize) -> Arc<Self> {
        let (open, _) = watch::channel(streams == 0);
        Arc::new(Self { left: AtomicUsize::new(streams), open })
    }

    /// One stream has its history.
    fn done(&self) {
        if self.left.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.open.send_replace(true);
        }
    }

    async fn wait(&self) {
        let mut rx = self.open.subscribe();
        let _ = tokio::time::timeout(GATE_TIMEOUT, rx.wait_for(|open| *open)).await;
    }
}

/// Spaces out REST calls to one exchange.
struct Pacer {
    gap: Duration,
    next: Mutex<Instant>,
}

impl Pacer {
    fn new(gap: Duration) -> Self {
        Self { gap, next: Mutex::new(Instant::now()) }
    }

    /// Waits for this caller's turn.
    async fn wait(&self) {
        let mut next = self.next.lock().await;
        let now = Instant::now();
        if *next > now {
            tokio::time::sleep_until(*next).await;
        }
        *next = (*next).max(now) + self.gap;
    }
}

/// Keeps one pair's bars on one timeframe current without a stream: loads
/// history, then fetches the newest bars just after each one closes.
struct Poll<A> {
    api: Arc<A>,
    permits: Arc<Semaphore>,
    pacer: Arc<Pacer>,
    native: String,
    pair_id: String,
    interval: Interval,
    bars: u16,
    gate: Arc<Gate>,
    events: mpsc::Sender<MarketEvent>,
}

impl<A: SpotApi> Poll<A> {
    async fn run(self) {
        self.gate.wait().await;
        if !self.fetch_until_done(self.bars).await {
            return;
        }
        loop {
            // Just after the open bar closes, plus a spread per pair so 200
            // pairs do not all ask in the same second.
            let now = now_ms();
            let close = self.interval.bucket_start(now) + self.interval.millis();
            let wait = u64::try_from(close - now).unwrap_or(0) + spread_ms(&self.pair_id);
            tokio::time::sleep(Duration::from_millis(wait)).await;
            if !self.fetch_until_done(3).await {
                return;
            }
        }
    }

    /// Retries with backoff. False once the engine is gone.
    async fn fetch_until_done(&self, limit: u16) -> bool {
        let mut backoff = Backoff::default();
        loop {
            match self.fetch(limit).await {
                Ok(()) => return true,
                Err(FeedError::Closed) => return false,
                Err(err) => {
                    tracing::debug!(pair = %self.pair_id, interval = %self.interval.as_str(), err = %ErrorChain(&err), "bar refresh failed");
                    backoff.wait().await;
                }
            }
        }
    }

    /// Sends the closed bars among the newest `limit`.
    async fn fetch(&self, limit: u16) -> Result<(), FeedError> {
        let Ok(_permit) = self.permits.acquire().await else { return Err(FeedError::Closed) };
        self.pacer.wait().await;
        let candles = self.api.candles(&self.native, self.interval, limit, None).await?;
        let (closed, _) = split_open(candles, self.interval, now_ms());
        self.events
            .send(MarketEvent::Backfill {
                pair_id: self.pair_id.clone(),
                interval: self.interval,
                candles: closed,
            })
            .await?;
        Ok(())
    }
}

/// 2 to 32 seconds, the same every time for a pair.
fn spread_ms(pair_id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    pair_id.hash(&mut h);
    2_000 + h.finish() % 30_000
}

/// Follows one pair on one timeframe.
struct Follow<A> {
    api: Arc<A>,
    hub: KlineHub,
    permits: Arc<Semaphore>,
    pacer: Arc<Pacer>,
    native: String,
    pair_id: String,
    interval: Interval,
    /// Load this many bars of history first (and again after a reconnect).
    backfill: Option<u16>,
    /// Told once the first history load is over.
    gate: Option<Arc<Gate>>,
    events: mpsc::Sender<MarketEvent>,
}

impl<A: SpotApi> Follow<A> {
    async fn run(self) {
        // Subscribe first: updates wait in the channel while history loads.
        let Some(mut watch) = self.hub.watch(&self.native, self.interval).await else {
            tracing::warn!(pair = %self.pair_id, "no room for another candle stream");
            if let Some(gate) = &self.gate {
                gate.done();
            }
            return;
        };
        let mut closer = Closer::default();
        let loaded = self.load_history().await;
        if let Some(gate) = &self.gate {
            gate.done();
        }
        match loaded {
            Ok(open) => closer.prime(open),
            Err(_) => return,
        }
        loop {
            match watch.events.recv().await {
                Ok(HubEvent::Candle { candle, closed }) => {
                    for (candle, closed) in closer.push(candle, closed) {
                        let event = MarketEvent::Candle {
                            pair_id: self.pair_id.clone(),
                            interval: self.interval,
                            candle,
                            closed,
                        };
                        if self.events.send(event).await.is_err() {
                            return;
                        }
                    }
                }
                Ok(HubEvent::Reconnected) => match self.load_history().await {
                    Ok(open) => closer.prime(open),
                    Err(_) => return,
                },
                // A burst outran us; the next update carries the same bar.
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    }

    /// Sends closed history and the open bar, and returns the open bar.
    /// `Err` only when the engine is gone.
    async fn load_history(&self) -> Result<Option<Candle>, FeedError> {
        let Some(limit) = self.backfill else { return Ok(None) };
        let Ok(_permit) = self.permits.acquire().await else { return Ok(None) };
        self.pacer.wait().await;
        let asked_at = now_ms();
        match self.api.candles(&self.native, self.interval, limit, None).await {
            Ok(candles) => {
                let (closed, open) = split_open(candles, self.interval, now_ms());
                self.events
                    .send(MarketEvent::Backfill {
                        pair_id: self.pair_id.clone(),
                        interval: self.interval,
                        candles: closed,
                    })
                    .await?;
                if let Some(candle) = open {
                    self.events
                        .send(MarketEvent::Candle {
                            pair_id: self.pair_id.clone(),
                            interval: self.interval,
                            candle,
                            closed: false,
                        })
                        .await?;
                    self.hub.seed(&self.native, self.interval, candle, asked_at);
                }
                Ok(open)
            }
            Err(err) => {
                tracing::warn!(pair = %self.pair_id, err = %ErrorChain(&err), "history load failed");
                Ok(None)
            }
        }
    }
}

/// Splits off the bar that is still open (its period has not ended yet).
pub(crate) fn split_open(
    mut candles: Vec<Candle>,
    interval: Interval,
    now_ms: i64,
) -> (Vec<Candle>, Option<Candle>) {
    let open = candles.last().filter(|c| c.open_time + interval.millis() > now_ms).copied();
    if open.is_some() {
        candles.pop();
    }
    (candles, open)
}

/// Some exchanges never flag a bar as final. When a newer bar starts, the
/// previous one is complete, so it is sent once more as closed.
#[derive(Default)]
pub(crate) struct Closer {
    last: Option<Candle>,
    closed_through: Option<i64>,
}

impl Closer {
    /// Starts from the open bar that history ended with, so it is closed
    /// when the next bar starts even if no live update for it came first.
    pub(crate) fn prime(&mut self, open: Option<Candle>) {
        if let Some(open) = open
            && self.last.is_none_or(|l| open.open_time > l.open_time)
        {
            self.last = Some(open);
        }
    }

    pub(crate) fn push(&mut self, candle: Candle, closed: bool) -> Vec<(Candle, bool)> {
        // A late update for an older bar would only confuse the engine.
        if self.last.is_some_and(|p| candle.open_time < p.open_time) {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(2);
        if let Some(prev) = self.last
            && candle.open_time > prev.open_time
            && self.closed_through.is_none_or(|t| prev.open_time > t)
        {
            out.push((prev, true));
            self.closed_through = Some(prev.open_time);
        }
        if closed {
            self.closed_through =
                Some(self.closed_through.map_or(candle.open_time, |t| t.max(candle.open_time)));
        }
        self.last = Some(candle);
        out.push((candle, closed));
        out
    }
}

/// Default ticker source: poll the REST snapshot.
pub async fn poll_tickers<A: SpotApi>(
    api: Arc<A>,
    ids: Arc<HashMap<String, String>>,
    events: mpsc::Sender<MarketEvent>,
) {
    let exchange = api.exchange();
    let mut tick = tokio::time::interval(POLL_EVERY);
    let mut failures = 0u32;
    let mut up = false;
    loop {
        tick.tick().await;
        match api.tickers().await {
            Ok(rows) => {
                failures = 0;
                if !up {
                    up = true;
                    if events.send(MarketEvent::Status { exchange, connected: true }).await.is_err()
                    {
                        return;
                    }
                }
                for (native, ticker) in rows {
                    let Some(pair_id) = ids.get(&native) else { continue };
                    let event = MarketEvent::Ticker { pair_id: pair_id.clone(), ticker };
                    if events.send(event).await.is_err() {
                        return;
                    }
                }
            }
            Err(err) => {
                failures += 1;
                tracing::warn!(%exchange, err = %ErrorChain(&err), "ticker poll failed");
                if failures >= POLL_FAILURES_DOWN && up {
                    up = false;
                    if events
                        .send(MarketEvent::Status { exchange, connected: false })
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_gate_opens_when_every_stream_has_history() {
        let gate = Gate::new(2);
        let waiting = tokio::spawn({
            let gate = Arc::clone(&gate);
            async move { gate.wait().await }
        });
        gate.done();
        tokio::task::yield_now().await;
        assert!(!waiting.is_finished(), "one stream still loading");
        gate.done();
        tokio::time::timeout(Duration::from_secs(1), waiting)
            .await
            .unwrap_or_else(|_| panic!("the gate should be open"))
            .unwrap_or_else(|e| panic!("{e}"));
        // A gate with nothing to wait for starts open.
        tokio::time::timeout(Duration::from_secs(1), Gate::new(0).wait())
            .await
            .unwrap_or_else(|_| panic!("open from the start"));
    }

    fn bar(t: i64) -> Candle {
        Candle {
            open_time: t,
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            volume: 1.0,
            taker_buy_volume: None,
        }
    }

    #[test]
    fn splits_the_open_bar() {
        let h = Interval::H1.millis();
        let (closed, open) = split_open(vec![bar(0), bar(h), bar(2 * h)], Interval::H1, 2 * h + 10);
        assert_eq!(closed.len(), 2);
        assert_eq!(open.map(|c| c.open_time), Some(2 * h));
        let (closed, open) = split_open(vec![bar(0), bar(h)], Interval::H1, 5 * h);
        assert_eq!((closed.len(), open), (2, None));
    }

    #[test]
    fn closer_closes_the_previous_bar_once() {
        let mut c = Closer::default();
        assert_eq!(c.push(bar(1), false), vec![(bar(1), false)]);
        assert_eq!(c.push(bar(1), false), vec![(bar(1), false)]);
        // A new bar starts: the old one is sent as closed first.
        assert_eq!(c.push(bar(2), false), vec![(bar(1), true), (bar(2), false)]);
        // The exchange closes bar 2 itself; no duplicate when bar 3 starts.
        assert_eq!(c.push(bar(2), true), vec![(bar(2), true)]);
        assert_eq!(c.push(bar(3), false), vec![(bar(3), false)]);
    }

    #[test]
    fn primed_closer_closes_the_history_bar() {
        let mut c = Closer::default();
        c.prime(Some(bar(1)));
        assert_eq!(c.push(bar(2), false), vec![(bar(1), true), (bar(2), false)]);
        // Priming with an older bar than one already seen changes nothing.
        c.prime(Some(bar(1)));
        assert_eq!(c.push(bar(2), false), vec![(bar(2), false)]);
    }

    #[test]
    fn closer_drops_late_older_bars() {
        let mut c = Closer::default();
        c.push(bar(5), false);
        assert!(c.push(bar(4), false).is_empty());
        assert_eq!(c.push(bar(6), false), vec![(bar(5), true), (bar(6), false)]);
    }
}
