//! Runs the futures sources: reads funding and open interest every minute
//! and long/short every 5 minutes, keeps liquidation streams open, and
//! publishes one [`FuturesBoard`] plus per-coin numbers for the screener.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use screeners_core::{
    CoinFutures, FuturesBoard, LiqSide, LiqTotal, Liquidation, LongShort, MarketEvent, OiSample,
    PerpStat, PerpVenue, SourceStatus,
};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use super::{binance, bybit, hyperliquid, okx};
use crate::{Backoff, ErrorChain, FeedError, now_ms};

const REFRESH: Duration = Duration::from_secs(60);
const LONG_SHORT_EVERY: i64 = 5 * 60_000;
/// Open interest is kept every 5 minutes for the 24h change and stored.
const SAMPLE_EVERY: i64 = 5 * 60_000;
const DAY: i64 = 24 * 3_600_000;
/// Coins whose per-symbol numbers (Binance open interest, OKX funding,
/// long/short, Bybit liquidations) are read.
const TOP: usize = 30;
const LONG_SHORT_TOP: usize = 30;
const KEEP_LIQUIDATIONS: usize = 50_000;
const SHOW_LIQUIDATIONS: usize = 300;
const DEFAULT_TOP: [&str; 10] =
    ["BTC", "ETH", "SOL", "XRP", "DOGE", "BNB", "ADA", "SUI", "LINK", "AVAX"];

/// Called with each set of new open interest samples, to store them.
pub type OnSamples = Arc<dyn Fn(Vec<OiSample>) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct FuturesConfig {
    pub venues: Vec<PerpVenue>,
    pub binance_rest: String,
    pub binance_ws: String,
    pub bybit_rest: String,
    pub bybit_ws: String,
    pub okx_rest: String,
    pub okx_ws: String,
    pub hyperliquid: String,
}

impl FuturesConfig {
    pub fn new(venues: Vec<PerpVenue>) -> Self {
        Self {
            venues,
            binance_rest: binance::DEFAULT_REST.into(),
            binance_ws: binance::DEFAULT_WS.into(),
            bybit_rest: bybit::DEFAULT_REST.into(),
            bybit_ws: bybit::DEFAULT_WS.into(),
            okx_rest: okx::DEFAULT_REST.into(),
            okx_ws: okx::DEFAULT_WS.into(),
            hyperliquid: hyperliquid::DEFAULT_URL.into(),
        }
    }
}

/// Funding, open interest and long/short were checked against all four
/// exchanges on 2026-12-28. Of the liquidation streams only OKX's has sent
/// a liquidation while being watched; Binance and Bybit connected and
/// accepted the subscription but the market was quiet.
fn liquidations_checked_live(venue: PerpVenue) -> bool {
    venue == PerpVenue::Okx
}

/// Runs until `events` closes. `history` is stored open interest to start
/// the 24h change from.
pub async fn run(
    cfg: FuturesConfig,
    events: mpsc::Sender<MarketEvent>,
    board: watch::Sender<Arc<FuturesBoard>>,
    history: Vec<OiSample>,
    on_samples: Option<OnSamples>,
) {
    let http = match reqwest::Client::builder().timeout(Duration::from_secs(20)).build() {
        Ok(http) => http,
        Err(err) => {
            tracing::error!(err = %ErrorChain(&err), "futures client failed to start");
            return;
        }
    };
    let top = Arc::new(Mutex::new(DEFAULT_TOP.map(String::from).to_vec()));
    let streams: Arc<Mutex<HashSet<PerpVenue>>> = Arc::default();
    let (liq_tx, mut liq_rx) = mpsc::channel(1024);
    for venue in cfg.venues.iter().copied().filter(|v| *v != PerpVenue::Hyperliquid) {
        tokio::spawn(liquidations(
            venue,
            cfg.clone(),
            http.clone(),
            top.clone(),
            streams.clone(),
            liq_tx.clone(),
        ));
    }
    drop(liq_tx);

    let mut state = State::new(&cfg.venues, history);
    let mut tick = tokio::time::interval(REFRESH);
    loop {
        tokio::select! {
            _ = tick.tick() => {
                let names = top.lock().unwrap_or_else(PoisonError::into_inner).clone();
                state.refresh(&cfg, &http, &names).await;
                let now = now_ms();
                if let (Some(samples), Some(f)) = (state.sample(now), &on_samples) {
                    f(samples);
                }
                *top.lock().unwrap_or_else(PoisonError::into_inner) = state.top(TOP);
                let coins = state.coins(now);
                if events.send(MarketEvent::Futures(coins.clone())).await.is_err() {
                    return;
                }
                let live = streams.lock().unwrap_or_else(PoisonError::into_inner).clone();
                board.send_replace(Arc::new(state.board(coins, &live, now)));
            }
            Some(liq) = liq_rx.recv() => state.add_liquidation(liq),
        }
    }
}

struct State {
    stats: HashMap<PerpVenue, Vec<PerpStat>>,
    status: HashMap<PerpVenue, SourceStatus>,
    long_short: HashMap<(PerpVenue, String), LongShort>,
    long_short_at: i64,
    /// Open interest by exchange and coin, oldest first.
    samples: HashMap<(PerpVenue, String), VecDeque<(i64, f64)>>,
    sampled_at: i64,
    liquidations: VecDeque<Liquidation>,
}

impl State {
    fn new(venues: &[PerpVenue], history: Vec<OiSample>) -> Self {
        let mut samples: HashMap<(PerpVenue, String), VecDeque<(i64, f64)>> = HashMap::new();
        let mut sorted = history;
        sorted.sort_by_key(|s| s.at);
        let sampled_at = sorted.last().map_or(0, |s| s.at);
        for s in sorted {
            samples.entry((s.venue, s.base)).or_default().push_back((s.at, s.usd));
        }
        let status = venues
            .iter()
            .map(|&venue| {
                let s = SourceStatus {
                    venue,
                    checked_live: true,
                    liquidations_checked_live: liquidations_checked_live(venue),
                    ok: false,
                    error: None,
                    updated_at: None,
                    liquidations: false,
                };
                (venue, s)
            })
            .collect();
        Self {
            stats: HashMap::new(),
            status,
            long_short: HashMap::new(),
            long_short_at: 0,
            samples,
            sampled_at,
            liquidations: VecDeque::new(),
        }
    }

    async fn refresh(&mut self, cfg: &FuturesConfig, http: &reqwest::Client, top: &[String]) {
        let now = now_ms();
        let mut relayed = Vec::new();
        for venue in cfg.venues.clone() {
            let got = match venue {
                PerpVenue::Hyperliquid => {
                    hyperliquid::stats(http, &cfg.hyperliquid).await.map(|(own, other)| {
                        relayed = other;
                        own
                    })
                }
                PerpVenue::Binance => binance::stats(http, &cfg.binance_rest, top).await,
                PerpVenue::Bybit => bybit::stats(http, &cfg.bybit_rest).await,
                PerpVenue::Okx => okx::stats(http, &cfg.okx_rest, top).await,
            };
            self.record(venue, got, now);
        }
        // Funding Hyperliquid relays fills in for exchanges we could not reach.
        for venue in [PerpVenue::Binance, PerpVenue::Bybit] {
            let failed = self.status.get(&venue).is_some_and(|s| !s.ok);
            if failed || !cfg.venues.contains(&venue) {
                let list: Vec<PerpStat> =
                    relayed.iter().filter(|s| s.venue == venue).cloned().collect();
                if !list.is_empty() {
                    self.stats.insert(venue, list);
                }
            }
        }
        if now - self.long_short_at >= LONG_SHORT_EVERY {
            self.long_short_at = now;
            let names = &top[..top.len().min(LONG_SHORT_TOP)];
            for venue in cfg.venues.clone() {
                let got = match venue {
                    PerpVenue::Binance => binance::long_short(http, &cfg.binance_rest, names).await,
                    PerpVenue::Bybit => bybit::long_short(http, &cfg.bybit_rest, names).await,
                    PerpVenue::Okx => okx::long_short(http, &cfg.okx_rest, names).await,
                    PerpVenue::Hyperliquid => continue,
                };
                match got {
                    Ok(list) => {
                        for ls in list {
                            self.long_short.insert((ls.venue, ls.base.clone()), ls);
                        }
                    }
                    Err(err) => {
                        tracing::debug!(venue = venue.as_str(), err = %ErrorChain(&err), "long/short read failed")
                    }
                }
            }
        }
    }

    fn record(&mut self, venue: PerpVenue, got: Result<Vec<PerpStat>, FeedError>, now: i64) {
        let Some(status) = self.status.get_mut(&venue) else { return };
        match got {
            Ok(list) => {
                status.ok = true;
                status.error = None;
                status.updated_at = Some(now);
                self.stats.insert(venue, list);
            }
            Err(err) => {
                if status.error.is_none() {
                    tracing::warn!(venue = venue.as_str(), err = %ErrorChain(&err), "futures read failed");
                }
                status.ok = false;
                status.error = Some(ErrorChain(&err).to_string());
                // Old numbers would look current; drop them after 5 minutes.
                if status.updated_at.is_none_or(|t| now - t > 5 * 60_000) {
                    self.stats.remove(&venue);
                }
            }
        }
    }

    /// Takes an open interest sample every [`SAMPLE_EVERY`], dropping ones
    /// older than a day and a bit.
    fn sample(&mut self, now: i64) -> Option<Vec<OiSample>> {
        if now - self.sampled_at < SAMPLE_EVERY {
            return None;
        }
        self.sampled_at = now;
        let mut out = Vec::new();
        for s in self.stats.values().flatten().filter(|s| !s.relayed) {
            let Some(usd) = s.open_interest_usd else { continue };
            let q = self.samples.entry((s.venue, s.base.clone())).or_default();
            q.push_back((now, usd));
            while q.front().is_some_and(|(t, _)| now - t > DAY + 3_600_000) {
                q.pop_front();
            }
            out.push(OiSample { venue: s.venue, base: s.base.clone(), at: now, usd });
        }
        self.samples.retain(|_, q| q.back().is_some_and(|(t, _)| now - t <= DAY));
        Some(out)
    }

    /// Coins by total open interest, largest first.
    fn top(&self, n: usize) -> Vec<String> {
        let mut oi: HashMap<&str, f64> = HashMap::new();
        for s in self.stats.values().flatten() {
            *oi.entry(&s.base).or_default() += s.open_interest_usd.unwrap_or_default();
        }
        let mut list: Vec<(&str, f64)> = oi.into_iter().filter(|(_, v)| *v > 0.0).collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        let top: Vec<String> = list.into_iter().take(n).map(|(b, _)| b.to_string()).collect();
        if top.is_empty() { DEFAULT_TOP.map(String::from).to_vec() } else { top }
    }

    fn coins(&self, now: i64) -> Vec<CoinFutures> {
        let mut by: HashMap<&str, Vec<&PerpStat>> = HashMap::new();
        for s in self.stats.values().flatten() {
            by.entry(&s.base).or_default().push(s);
        }
        let mut out: Vec<CoinFutures> = by
            .into_iter()
            .map(|(base, list)| {
                let rates: Vec<f64> =
                    list.iter().filter_map(|s| s.funding.map(|f| f.per_8h_pct())).collect();
                let oi: Vec<f64> = list.iter().filter_map(|s| s.open_interest_usd).collect();
                CoinFutures {
                    base: base.to_string(),
                    funding_8h_pct: (!rates.is_empty())
                        .then(|| rates.iter().sum::<f64>() / rates.len() as f64),
                    open_interest_usd: (!oi.is_empty()).then(|| oi.iter().sum()),
                    oi_change_1h_pct: self.oi_change(base, &list, now, 3_600_000),
                    oi_change_4h_pct: self.oi_change(base, &list, now, 4 * 3_600_000),
                    oi_change_24h_pct: self.oi_change(base, &list, now, DAY),
                }
            })
            .collect();
        out.sort_by(|a, b| {
            b.open_interest_usd
                .unwrap_or_default()
                .total_cmp(&a.open_interest_usd.unwrap_or_default())
        });
        out
    }

    /// Change against the sample nearest `window` ago, over the exchanges
    /// that have both numbers, so one going quiet does not look like a drop.
    fn oi_change(&self, base: &str, list: &[&PerpStat], now: i64, window: i64) -> Option<f64> {
        // Samples are 5 minutes apart; allow a little more than one step.
        let slack = (window / 6).min(30 * 60_000);
        let (mut then, mut current) = (0.0, 0.0);
        for s in list.iter().filter(|s| !s.relayed) {
            let Some(usd) = s.open_interest_usd else { continue };
            let Some(q) = self.samples.get(&(s.venue, base.to_string())) else { continue };
            let old = q
                .iter()
                .filter(|(t, _)| (now - t - window).abs() <= slack)
                .min_by_key(|(t, _)| (now - t - window).abs());
            if let Some((_, v)) = old {
                then += v;
                current += usd;
            }
        }
        (then > 0.0).then_some((current - then) / then * 100.0)
    }

    fn add_liquidation(&mut self, liq: Liquidation) {
        self.liquidations.push_front(liq);
        let cutoff = now_ms() - DAY;
        while self.liquidations.len() > KEEP_LIQUIDATIONS
            || self.liquidations.back().is_some_and(|l| l.at < cutoff)
        {
            self.liquidations.pop_back();
        }
    }

    fn board(
        &self,
        coins: Vec<CoinFutures>,
        streams: &HashSet<PerpVenue>,
        now: i64,
    ) -> FuturesBoard {
        let mut stats: Vec<PerpStat> = self.stats.values().flatten().cloned().collect();
        stats.sort_by(|a, b| a.base.cmp(&b.base).then(a.venue.cmp(&b.venue)));
        let mut long_short: Vec<LongShort> = self.long_short.values().cloned().collect();
        long_short.sort_by(|a, b| a.base.cmp(&b.base).then(a.venue.cmp(&b.venue)));
        let mut sources: Vec<SourceStatus> = self.status.values().cloned().collect();
        for s in &mut sources {
            s.liquidations = streams.contains(&s.venue);
        }
        sources.sort_by_key(|s| s.venue);
        FuturesBoard {
            stats,
            coins,
            long_short,
            liquidations: self.liquidations.iter().take(SHOW_LIQUIDATIONS).cloned().collect(),
            liquidation_totals: liquidation_totals(&self.liquidations, now),
            sources,
            updated_at: now,
        }
    }
}

fn liquidation_totals(list: &VecDeque<Liquidation>, now: i64) -> Vec<LiqTotal> {
    let mut by: HashMap<&str, LiqTotal> = HashMap::new();
    for l in list {
        let t = by.entry(&l.base).or_insert_with(|| LiqTotal {
            base: l.base.clone(),
            long_1h: 0.0,
            short_1h: 0.0,
            long_4h: 0.0,
            short_4h: 0.0,
            long_24h: 0.0,
            short_24h: 0.0,
        });
        let age = now - l.at;
        let long = l.side == LiqSide::Long;
        for (window, long_slot, short_slot) in [
            (3_600_000, &mut t.long_1h, &mut t.short_1h),
            (4 * 3_600_000, &mut t.long_4h, &mut t.short_4h),
            (DAY, &mut t.long_24h, &mut t.short_24h),
        ] {
            if age <= window {
                *(if long { long_slot } else { short_slot }) += l.usd;
            }
        }
    }
    let mut out: Vec<LiqTotal> = by.into_values().collect();
    out.sort_by(|a, b| (b.long_24h + b.short_24h).total_cmp(&(a.long_24h + a.short_24h)));
    out
}

/// Keeps one exchange's liquidation stream open.
async fn liquidations(
    venue: PerpVenue,
    cfg: FuturesConfig,
    http: reqwest::Client,
    top: Arc<Mutex<Vec<String>>>,
    live: Arc<Mutex<HashSet<PerpVenue>>>,
    tx: mpsc::Sender<Liquidation>,
) {
    let mut backoff = Backoff::new(Duration::from_secs(5), Duration::from_secs(15 * 60));
    loop {
        let (url, subscribe, ping): (String, Vec<String>, Option<&str>) = match venue {
            PerpVenue::Binance => (binance::liquidation_url(&cfg.binance_ws), Vec::new(), None),
            PerpVenue::Bybit => {
                let names = top.lock().unwrap_or_else(PoisonError::into_inner).clone();
                (
                    bybit::liquidation_url(&cfg.bybit_ws),
                    bybit::liquidation_subscriptions(&names),
                    Some(r#"{"op":"ping"}"#),
                )
            }
            PerpVenue::Okx => (
                okx::liquidation_url(&cfg.okx_ws),
                vec![okx::LIQUIDATION_SUBSCRIBE.to_string()],
                Some("ping"),
            ),
            PerpVenue::Hyperliquid => return,
        };
        let sizes = if venue == PerpVenue::Okx {
            match okx::contract_sizes(&http, &cfg.okx_rest).await {
                Ok(sizes) => sizes,
                Err(err) => {
                    tracing::debug!(err = %ErrorChain(&err), "okx contract sizes failed");
                    backoff.wait().await;
                    continue;
                }
            }
        } else {
            HashMap::new()
        };
        match stream_once(venue, &url, &subscribe, ping, &sizes, &top, &live, &tx).await {
            Ok(()) => return,
            Err(err) => {
                tracing::debug!(venue = venue.as_str(), err = %err, "liquidation stream dropped");
                live.lock().unwrap_or_else(PoisonError::into_inner).remove(&venue);
                backoff.wait().await;
            }
        }
    }
}

/// `Ok` means the receiver is gone and the task should stop.
#[allow(clippy::too_many_arguments)]
async fn stream_once(
    venue: PerpVenue,
    url: &str,
    subscribe: &[String],
    ping: Option<&str>,
    sizes: &HashMap<String, f64>,
    top: &Mutex<Vec<String>>,
    live: &Mutex<HashSet<PerpVenue>>,
    tx: &mpsc::Sender<Liquidation>,
) -> Result<(), String> {
    let (mut socket, _) = connect_async(url).await.map_err(|e| ErrorChain(&e).to_string())?;
    for msg in subscribe {
        socket.send(Message::text(msg.clone())).await.map_err(|e| e.to_string())?;
    }
    live.lock().unwrap_or_else(PoisonError::into_inner).insert(venue);
    // Bybit streams per symbol, so coins that join the top list are added.
    let mut subscribed: HashSet<String> =
        top.lock().unwrap_or_else(PoisonError::into_inner).iter().cloned().collect();
    let mut pinger = tokio::time::interval(Duration::from_secs(20));
    loop {
        tokio::select! {
            msg = socket.next() => match msg {
                Some(Ok(Message::Text(text))) => {
                    let list = match venue {
                        PerpVenue::Binance => binance::parse_liquidation(&text).into_iter().collect(),
                        PerpVenue::Bybit => bybit::parse_liquidations(&text),
                        PerpVenue::Okx => okx::parse_liquidations(&text, sizes),
                        PerpVenue::Hyperliquid => Vec::new(),
                    };
                    for liq in list {
                        if tx.send(liq).await.is_err() {
                            return Ok(());
                        }
                    }
                }
                Some(Ok(_)) => {}
                Some(Err(e)) => return Err(e.to_string()),
                None => return Err("closed".into()),
            },
            _ = pinger.tick() => {
                if let Some(p) = ping {
                    socket.send(Message::text(p)).await.map_err(|e| e.to_string())?;
                }
                if venue == PerpVenue::Bybit {
                    let fresh: Vec<String> = top
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .iter()
                        .filter(|b| !subscribed.contains(*b))
                        .cloned()
                        .collect();
                    for msg in bybit::liquidation_subscriptions(&fresh) {
                        socket.send(Message::text(msg)).await.map_err(|e| e.to_string())?;
                    }
                    subscribed.extend(fresh);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screeners_core::Funding;

    fn stat(venue: PerpVenue, base: &str, oi: f64, rate: f64, hours: f64) -> PerpStat {
        PerpStat {
            venue,
            base: base.into(),
            funding: Some(Funding { rate, interval_hours: hours, next_at: None }),
            open_interest_usd: Some(oi),
            mark: Some(1.0),
            relayed: false,
        }
    }

    #[test]
    fn coins_average_funding_and_add_open_interest() {
        let now = 10 * DAY;
        let mut s = State::new(
            &PerpVenue::ALL,
            vec![
                OiSample {
                    venue: PerpVenue::Hyperliquid,
                    base: "BTC".into(),
                    at: now - DAY,
                    usd: 100.0,
                },
                OiSample {
                    venue: PerpVenue::Okx,
                    base: "BTC".into(),
                    at: now - DAY + 10 * 60_000,
                    usd: 200.0,
                },
                // Too far from 24h ago to count.
                OiSample {
                    venue: PerpVenue::Bybit,
                    base: "BTC".into(),
                    at: now - 2 * DAY,
                    usd: 50.0,
                },
            ],
        );
        s.stats.insert(
            PerpVenue::Hyperliquid,
            vec![stat(PerpVenue::Hyperliquid, "BTC", 150.0, 0.00001, 1.0)],
        );
        s.stats.insert(PerpVenue::Okx, vec![stat(PerpVenue::Okx, "BTC", 250.0, 0.0001, 8.0)]);
        s.stats.insert(PerpVenue::Bybit, vec![stat(PerpVenue::Bybit, "BTC", 1000.0, 0.0001, 8.0)]);
        let coins = s.coins(now);
        let btc = &coins[0];
        assert_eq!(btc.open_interest_usd, Some(1400.0));
        assert!(
            (btc.funding_8h_pct.unwrap_or_default() - (0.008 + 0.01 + 0.01) / 3.0).abs() < 1e-12
        );
        // Hyperliquid and OKX only: 300 -> 400.
        assert!((btc.oi_change_24h_pct.unwrap_or_default() - 100.0 / 3.0).abs() < 1e-9);
        assert_eq!(s.top(1), vec!["BTC".to_string()]);
    }

    #[test]
    fn failed_sources_drop_old_numbers_and_samples_are_spaced() {
        let t0 = 10 * DAY;
        let mut s = State::new(&[PerpVenue::Okx], Vec::new());
        s.record(PerpVenue::Okx, Ok(vec![stat(PerpVenue::Okx, "ETH", 5.0, 0.0, 8.0)]), t0);
        assert!(s.sample(t0).is_some_and(|v| v.len() == 1));
        assert!(s.sample(t0 + 60_000).is_none(), "too soon");
        s.record(PerpVenue::Okx, Err(FeedError::RateLimited(None)), t0 + 60_000);
        assert!(s.stats.contains_key(&PerpVenue::Okx), "kept for a while");
        s.record(PerpVenue::Okx, Err(FeedError::RateLimited(None)), t0 + 6 * 60_000);
        assert!(!s.stats.contains_key(&PerpVenue::Okx));
        assert!(s.status[&PerpVenue::Okx].error.is_some());
    }

    #[test]
    fn liquidations_add_up_by_window() {
        let now = 10 * DAY;
        let liq = |side, usd, ago| Liquidation {
            venue: PerpVenue::Binance,
            base: "BTC".into(),
            side,
            price: 1.0,
            usd,
            at: now - ago,
        };
        let list: VecDeque<Liquidation> = [
            liq(LiqSide::Long, 10.0, 60_000),
            liq(LiqSide::Short, 20.0, 2 * 3_600_000),
            liq(LiqSide::Long, 40.0, 10 * 3_600_000),
        ]
        .into();
        let t = &liquidation_totals(&list, now)[0];
        assert_eq!(
            (t.long_1h, t.short_1h, t.long_4h, t.short_4h, t.long_24h, t.short_24h),
            (10.0, 0.0, 10.0, 20.0, 50.0, 20.0)
        );
    }
}
