//! `/ws`: live screen results, market summary and chart candles.
//!
//! One task per connection. The task owns a [`Session`] and wakes up on five
//! things: a client message, a new engine snapshot, a candle for the chart
//! the client has open, an alert for the signed-in user, or the keepalive
//! timer. The snapshot channel only
//! keeps the latest value, so a slow client skips intermediate snapshots
//! instead of building up a backlog.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use screeners_core::metrics::METRICS;
use screeners_core::{
    CandleStream, ClientMessage, ErrorCode, Exchange, MAX_CANDLE_STREAMS, MarketSummary, OrderBook,
    ServerMessage, TradePrint,
};
use screeners_engine::Snapshot;
use screeners_feeds::depth::{DepthEvent, DepthHub, DepthWatch};
use screeners_feeds::hub::{HubEvent, KlineWatch};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};
use tokio::time::Instant;
use uuid::Uuid;

use crate::alerts::UserEvent;
use crate::app::AppState;
use crate::auth::MaybeUser;
use crate::candles::Charts;
use crate::net::{ConnGuard, client_ip, origin_allowed};
use crate::shared_views::{Feed, Rendered, SharedViews};

const MAX_MESSAGE_BYTES: usize = 16 * 1024;
const SOCKET_BUFFER: usize = 16 * 1024;
const KEEPALIVE: Duration = Duration::from_secs(20);
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Client messages allowed per window before they get `rate_limited`.
const MSG_LIMIT: u32 = 10;
const MSG_WINDOW: Duration = Duration::from_secs(5);
/// The summary strip does not need to move faster than this.
const SUMMARY_EVERY: Duration = Duration::from_secs(2);
/// Order book and trade updates go out at most this often.
const DEPTH_EVERY: Duration = Duration::from_millis(250);
/// Trades held between flushes; a burst beyond this keeps the newest.
const MAX_HELD_TRADES: usize = 200;

pub async fn upgrade(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if !origin_allowed(&headers, &state.cfg.trusted_origins) {
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let ip = client_ip(&headers, peer, state.cfg.trust_proxy);
    let Some(guard) = state.ws_limiter.try_acquire(ip) else {
        return (StatusCode::TOO_MANY_REQUESTS, "too many connections").into_response();
    };
    let mut session = Session::new(state.snapshots.clone(), state.charts.clone());
    session.shared = Arc::clone(&state.shared_views);
    session.depth_hub = state.depth.clone();
    // Alerts reach a tab only if it was signed in when it connected; the
    // client reconnects after signing in or out.
    if let (Some(user), Some(alerts)) = (user, &state.alerts) {
        session.alerts = Some((user.id, alerts.events.subscribe()));
    }
    // Client messages are small and every send is flushed, so the 128 KiB
    // default buffers would only cost memory with thousands of clients.
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .max_frame_size(MAX_MESSAGE_BYTES)
        .read_buffer_size(SOCKET_BUFFER)
        .write_buffer_size(SOCKET_BUFFER)
        .on_upgrade(move |socket| run(socket, session, guard))
}

/// The order book and trades of the pair the client watches.
struct Depth {
    pair_id: String,
    watch: DepthWatch,
    book: bool,
    trades: bool,
    min_quote: f64,
    latest: Option<Arc<OrderBook>>,
    held: Vec<TradePrint>,
}

/// One live candle feed the client follows.
struct Chart {
    stream: CandleStream,
    watch: Option<KlineWatch>,
}

struct Session {
    snapshots: watch::Receiver<Arc<Snapshot>>,
    charts: Option<Arc<Charts>>,
    /// Screen feeds shared by every client on the same screen.
    shared: Arc<SharedViews>,
    /// The client's screen feed and the last snapshot it was brought up to.
    view: Option<(Arc<Feed>, Option<u64>)>,
    /// The first screen after a subscribe, sent with the reply.
    first: Option<Rendered>,
    /// Candle feeds for the charts and compare lines the client has open.
    open: Vec<Chart>,
    /// Version of each charted pair's row the client has: `updated_at` and
    /// the stale flag.
    sent_rows: HashMap<String, (i64, bool)>,
    summary: Option<(Instant, MarketSummary)>,
    /// The signed-in user and the alert feed, if any.
    alerts: Option<(Uuid, broadcast::Receiver<UserEvent>)>,
    depth_hub: Option<DepthHub>,
    depth: Option<Depth>,
}

impl Session {
    fn new(snapshots: watch::Receiver<Arc<Snapshot>>, charts: Option<Arc<Charts>>) -> Self {
        Self {
            snapshots,
            charts,
            shared: Arc::default(),
            view: None,
            first: None,
            open: Vec::new(),
            sent_rows: HashMap::new(),
            summary: None,
            alerts: None,
            depth_hub: None,
            depth: None,
        }
    }

    fn watch_depth(
        &mut self,
        pair_id: Option<String>,
        book: bool,
        trades: bool,
        min_quote: f64,
    ) -> Vec<ServerMessage> {
        let Some(pair_id) = pair_id.filter(|_| book || trades) else {
            self.depth = None;
            return vec![];
        };
        if let Some(d) = self.depth.as_mut().filter(|d| d.pair_id == pair_id) {
            (d.book, d.trades, d.min_quote) = (book, trades, min_quote.max(0.0));
            return vec![];
        }
        let snap = self.snapshots.borrow().clone();
        let Some(pair) = snap.pairs.get(&pair_id) else {
            return vec![error(ErrorCode::UnknownPair, "unknown pair")];
        };
        let Some(hub) = self.depth_hub.as_ref().filter(|_| pair.exchange == Exchange::Binance)
        else {
            self.depth = None;
            return vec![error(
                ErrorCode::Unavailable,
                "the order book is only available for Binance pairs so far",
            )];
        };
        self.depth = Some(Depth {
            watch: hub.watch(&pair.native),
            pair_id,
            book,
            trades,
            min_quote: min_quote.max(0.0),
            latest: None,
            held: Vec::new(),
        });
        vec![]
    }

    fn on_depth(&mut self, event: Result<DepthEvent, RecvError>) {
        let Some(d) = self.depth.as_mut() else { return };
        match event {
            Ok(DepthEvent::Book(book)) => d.latest = Some(book),
            Ok(DepthEvent::Trade(t)) if d.trades && t.price * t.qty >= d.min_quote => {
                if d.held.len() == MAX_HELD_TRADES {
                    d.held.remove(0);
                }
                d.held.push(t);
            }
            Ok(DepthEvent::Trade(_)) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => self.depth = None,
        }
    }

    /// What piled up since the last flush.
    fn flush_depth(&mut self) -> Vec<ServerMessage> {
        let Some(d) = self.depth.as_mut() else { return vec![] };
        let mut out = Vec::new();
        if let Some(book) = d.latest.take().filter(|_| d.book) {
            out.push(ServerMessage::Book { pair_id: d.pair_id.clone(), book: (*book).clone() });
        }
        if !d.held.is_empty() {
            out.push(ServerMessage::Trades {
                pair_id: d.pair_id.clone(),
                trades: std::mem::take(&mut d.held),
            });
        }
        out
    }

    async fn on_client(&mut self, parsed: Option<ClientMessage>) -> Vec<ServerMessage> {
        match parsed {
            None => vec![error(ErrorCode::BadMessage, "could not parse message")],
            Some(ClientMessage::Ping) => vec![ServerMessage::Pong {
                now: time::OffsetDateTime::now_utc().unix_timestamp_nanos() as i64 / 1_000_000,
            }],
            Some(ClientMessage::Unsubscribe) => {
                self.view = None;
                self.first = None;
                vec![]
            }
            Some(ClientMessage::Subscribe { screen }) => {
                if let Err(err) = screen.validate() {
                    return vec![error(ErrorCode::InvalidScreen, &err.to_string())];
                }
                let snap = self.snapshots.borrow_and_update().clone();
                let feed = self.shared.feed(screen);
                self.first = feed.render(None, &snap);
                // Seq 0 is the placeholder from before the engine's first
                // publish; the client gets its first screen with the next one.
                self.view = Some((feed, (snap.seq > 0).then_some(snap.seq)));
                vec![]
            }
            Some(ClientMessage::UnwatchCandles) => self.watch_set(Vec::new()).await,
            Some(ClientMessage::WatchDepth { pair_id, book, trades, min_quote }) => {
                self.watch_depth(pair_id, book, trades, min_quote)
            }
            Some(ClientMessage::WatchCandles { pair_id, interval }) => {
                self.watch_set(vec![CandleStream { pair_id, interval }]).await
            }
            Some(ClientMessage::WatchCandlesSet { streams }) => {
                if streams.len() > MAX_CANDLE_STREAMS {
                    return vec![error(
                        ErrorCode::BadMessage,
                        &format!("at most {MAX_CANDLE_STREAMS} candle feeds at once"),
                    )];
                }
                self.watch_set(streams).await
            }
        }
    }

    /// Follows exactly `wanted`: feeds already open stay open, the rest are
    /// opened or dropped. Dropping first means switching charts never holds
    /// more upstream streams than needed.
    async fn watch_set(&mut self, mut wanted: Vec<CandleStream>) -> Vec<ServerMessage> {
        let mut seen = HashSet::new();
        wanted.retain(|s| seen.insert(s.clone()));
        self.open.retain(|c| wanted.contains(&c.stream));
        let snap = self.snapshots.borrow().clone();
        let mut out = Vec::new();
        for stream in wanted {
            if self.open.iter().any(|c| c.stream == stream) {
                continue;
            }
            let Some(pair) = snap.pairs.get(&stream.pair_id) else {
                out.push(error(ErrorCode::UnknownPair, "unknown pair"));
                continue;
            };
            let Some(charts) = &self.charts else {
                out.push(error(ErrorCode::Unavailable, "live candles are not available"));
                continue;
            };
            let Some(watch) = charts.watch(pair, stream.interval).await else {
                out.push(error(
                    ErrorCode::Unavailable,
                    "live candles are not available for this pair right now",
                ));
                continue;
            };
            self.open.push(Chart { stream, watch: Some(watch) });
        }
        let open = &self.open;
        self.sent_rows.retain(|pair, _| open.iter().any(|c| &c.stream.pair_id == pair));
        out.extend(self.pair_rows(&snap));
        out
    }

    fn on_snapshot(&mut self, snap: &Arc<Snapshot>) -> Vec<Out> {
        let mut out = Vec::new();
        if let Some((feed, seen)) = &mut self.view {
            if let Some(update) = feed.render(*seen, snap) {
                out.push(Out::Shared(update));
            }
            if snap.seq > 0 {
                *seen = Some(snap.seq);
            }
        }
        out.extend(self.pair_rows(snap).into_iter().map(Out::Msg));
        if let Some(msg) = self.summary(snap, false) {
            out.push(Out::Msg(msg));
        }
        out
    }

    /// The first screen after a subscribe, if one is waiting.
    fn take_first(&mut self) -> Option<Out> {
        self.first.take().map(Out::Shared)
    }

    fn on_candle(&self, index: usize, event: HubEvent) -> Option<ServerMessage> {
        let chart = self.open.get(index)?;
        let (pair_id, interval) = (chart.stream.pair_id.clone(), chart.stream.interval);
        Some(match event {
            HubEvent::Candle { candle, closed } => {
                ServerMessage::Candle { pair_id, interval, candle, closed }
            }
            HubEvent::Reconnected => ServerMessage::ResyncCandles { pair_id, interval },
        })
    }

    /// Rows of the charted pairs that changed since the last ones sent.
    fn pair_rows(&mut self, snap: &Snapshot) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for chart in &self.open {
            let id = &chart.stream.pair_id;
            let Some(row) = snap.rows.iter().find(|r| &r.id == id) else { continue };
            let version = (row.updated_at, row.stale);
            if self.sent_rows.get(id) == Some(&version) {
                continue;
            }
            self.sent_rows.insert(id.clone(), version);
            out.push(ServerMessage::PairRow { row: Box::new(row.clone()) });
        }
        out
    }

    /// The summary, when it changed and the last one is old enough.
    fn summary(&mut self, snap: &Snapshot, force: bool) -> Option<ServerMessage> {
        if snap.summary.pairs == 0 {
            return None;
        }
        if let Some((at, last)) = &self.summary
            && !force
            && (at.elapsed() < SUMMARY_EVERY || *last == snap.summary)
        {
            return None;
        }
        self.summary = Some((Instant::now(), snap.summary.clone()));
        Some(ServerMessage::Summary { summary: snap.summary.clone() })
    }
}

/// A message for one client, or an update shared with others on its screen.
enum Out {
    Msg(ServerMessage),
    Shared(Rendered),
}

impl Out {
    fn frame(self, json: bool) -> Option<Message> {
        match self {
            Out::Shared(r) if !json => Some(Message::Binary(r.bin)),
            Out::Shared(r) => encode(&r.msg, true),
            Out::Msg(msg) => encode(&msg, json),
        }
    }
}

/// Counts open sockets for the metrics while it lives.
struct ClientCount;

impl ClientCount {
    fn new() -> Self {
        METRICS.ws_clients.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

impl Drop for ClientCount {
    fn drop(&mut self) {
        METRICS.ws_clients.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn run(mut socket: WebSocket, mut session: Session, _guard: ConnGuard) {
    // Reply in JSON if the client speaks JSON (debug builds only).
    let mut json = false;
    let mut last_seen = Instant::now();
    let mut window = (Instant::now(), 0u32);
    let mut keepalive = tokio::time::interval(KEEPALIVE);
    let mut depth_tick = tokio::time::interval(DEPTH_EVERY);
    keepalive.reset();

    let first = session.snapshots.borrow().clone();
    let mut outgoing: Vec<Out> = session.summary(&first, true).into_iter().map(Out::Msg).collect();
    let _counted = ClientCount::new();
    // Set when `outgoing` was built from a snapshot, for the send-delay metric.
    let mut built_at: Option<std::time::Instant> = None;

    loop {
        for out in outgoing.drain(..) {
            let Some(frame) = out.frame(json) else { continue };
            METRICS.sent(frame_len(&frame));
            if socket.send(frame).await.is_err() {
                return;
            }
        }
        if let Some(at) = built_at.take() {
            METRICS.send_delay.observe(at.elapsed().as_secs_f64());
        }

        tokio::select! {
            incoming = socket.recv() => {
                let Some(Ok(msg)) = incoming else { break };
                last_seen = Instant::now();
                let parsed = match msg {
                    Message::Binary(bytes) => rmp_serde::from_slice::<ClientMessage>(&bytes).ok(),
                    Message::Text(text) if cfg!(debug_assertions) => {
                        json = true;
                        serde_json::from_str::<ClientMessage>(&text).ok()
                    }
                    Message::Text(_) => None,
                    // Includes Close: keep reading so the next `recv` flushes
                    // the automatic close reply, then returns `None`.
                    _ => continue,
                };
                if window.0.elapsed() >= MSG_WINDOW {
                    window = (Instant::now(), 0);
                }
                window.1 += 1;
                outgoing = if window.1 > MSG_LIMIT {
                    vec![Out::Msg(error(ErrorCode::RateLimited, "too many messages"))]
                } else {
                    let replies = session.on_client(parsed).await;
                    session.take_first().into_iter().chain(replies.into_iter().map(Out::Msg)).collect()
                };
            }
            changed = session.snapshots.changed() => {
                if changed.is_err() { break }
                let snap = session.snapshots.borrow_and_update().clone();
                outgoing = session.on_snapshot(&snap);
                if !outgoing.is_empty() {
                    built_at = snap.built_at;
                }
            }
            (index, event) = next_candle(&mut session.open) => match event {
                Ok(event) => outgoing = session.on_candle(index, event).into_iter().map(Out::Msg).collect(),
                // A burst outran this client; the next update corrects the bar.
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => {
                    if let Some(chart) = session.open.get_mut(index) {
                        chart.watch = None;
                    }
                }
            },
            event = next_alert(&mut session.alerts) => match event {
                Some(alert) => outgoing = vec![Out::Msg(ServerMessage::Alert { alert })],
                None => session.alerts = None,
            },
            event = next_depth(&mut session.depth) => session.on_depth(event),
            _ = depth_tick.tick() => outgoing = session.flush_depth().into_iter().map(Out::Msg).collect(),
            _ = keepalive.tick() => {
                if last_seen.elapsed() > IDLE_TIMEOUT { break }
                if socket.send(Message::Ping(Bytes::new())).await.is_err() { break }
            }
        }
    }
}

/// The next alert for this session's user. `None` when the feed closed.
async fn next_alert(
    alerts: &mut Option<(Uuid, broadcast::Receiver<UserEvent>)>,
) -> Option<screeners_core::AlertEvent> {
    let Some((user_id, rx)) = alerts.as_mut() else { return std::future::pending().await };
    loop {
        match rx.recv().await {
            Ok(e) if e.user_id == *user_id => return Some(e.event),
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
    }
}

/// The next event from any open candle feed, with the feed's index.
/// The next book or trade for the watched pair, or never without one.
async fn next_depth(depth: &mut Option<Depth>) -> Result<DepthEvent, RecvError> {
    match depth {
        Some(d) => d.watch.events.recv().await,
        None => std::future::pending().await,
    }
}

async fn next_candle(open: &mut [Chart]) -> (usize, Result<HubEvent, RecvError>) {
    let feeds: Vec<_> = open
        .iter_mut()
        .enumerate()
        .filter_map(|(i, c)| {
            let watch = c.watch.as_mut()?;
            Some(Box::pin(async move { (i, watch.events.recv().await) }))
        })
        .collect();
    if feeds.is_empty() {
        return std::future::pending().await;
    }
    futures_util::future::select_all(feeds).await.0
}

fn error(code: ErrorCode, message: &str) -> ServerMessage {
    ServerMessage::Error { code, message: message.to_string() }
}

fn frame_len(frame: &Message) -> usize {
    match frame {
        Message::Binary(b) => b.len(),
        Message::Text(t) => t.len(),
        _ => 0,
    }
}

fn encode(msg: &ServerMessage, json: bool) -> Option<Message> {
    let result = if json {
        serde_json::to_string(msg).map(|s| Message::Text(s.into())).map_err(|e| e.to_string())
    } else {
        rmp_serde::to_vec_named(msg).map(|b| Message::Binary(b.into())).map_err(|e| e.to_string())
    };
    result.map_err(|err| tracing::error!(%err, "failed to encode message")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use screeners_core::{Exchange, Interval, Pair, Row};

    fn snapshot_with(row: Row) -> Snapshot {
        let pair = Pair {
            exchange: Exchange::Binance,
            base: row.base.clone(),
            quote: row.quote.clone(),
            native: format!("{}{}", row.base, row.quote),
            price_decimals: None,
        };
        let summary = screeners_core::summarize(std::slice::from_ref(&row));
        Snapshot {
            seq: 1,
            pairs: Arc::new(HashMap::from([(row.id.clone(), pair)])),
            rows: Arc::new(vec![row].into()),
            summary,
            ..Snapshot::default()
        }
    }

    fn row(updated_at: i64) -> Row {
        Row {
            id: "binance:BTC-USDT".into(),
            exchange: Exchange::Binance,
            base: "BTC".into(),
            quote: "USDT".into(),
            price: 1.0,
            price_decimals: None,
            change_24h_pct: 1.0,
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
            rsi14_15m: None,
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
        }
    }

    #[tokio::test]
    async fn depth_watches_check_the_pair_and_exchange() {
        let (_tx, rx) = watch::channel(Arc::new(snapshot_with(row(1))));
        let mut session = Session::new(rx, None);
        session.depth_hub = Some(DepthHub::binance("ws://127.0.0.1:9"));
        let out = session.watch_depth(Some("binance:NOPE-USDT".into()), true, false, 0.0);
        assert!(matches!(
            out.as_slice(),
            [ServerMessage::Error { code: ErrorCode::UnknownPair, .. }]
        ));
        assert!(session.watch_depth(Some("binance:BTC-USDT".into()), true, false, 0.0).is_empty());
        assert!(session.depth.is_some());
        // Changing what to show keeps the same feed; nothing to show stops it.
        assert!(session.watch_depth(Some("binance:BTC-USDT".into()), false, true, 1e5).is_empty());
        assert_eq!(session.depth.as_ref().map(|d| (d.book, d.trades)), Some((false, true)));
        assert!(session.watch_depth(Some("binance:BTC-USDT".into()), false, false, 0.0).is_empty());
        assert!(session.depth.is_none());
    }

    #[tokio::test]
    async fn unknown_pairs_and_missing_hub_are_reported() {
        let (_tx, rx) = watch::channel(Arc::new(snapshot_with(row(1))));
        let mut session = Session::new(rx, None);
        let out = session
            .on_client(Some(ClientMessage::WatchCandles {
                pair_id: "binance:NOPE-USDT".into(),
                interval: Interval::H1,
            }))
            .await;
        assert!(matches!(
            out.as_slice(),
            [ServerMessage::Error { code: ErrorCode::UnknownPair, .. }]
        ));
        let out = session
            .on_client(Some(ClientMessage::WatchCandles {
                pair_id: "binance:BTC-USDT".into(),
                interval: Interval::H1,
            }))
            .await;
        assert!(matches!(
            out.as_slice(),
            [ServerMessage::Error { code: ErrorCode::Unavailable, .. }]
        ));
    }

    fn chart(pair_id: &str, interval: Interval) -> Chart {
        Chart { stream: CandleStream { pair_id: pair_id.into(), interval }, watch: None }
    }

    #[test]
    fn pair_row_is_sent_once_per_version() {
        let (_tx, rx) = watch::channel(Arc::new(Snapshot::default()));
        let mut session = Session::new(rx, None);
        // Two charts of the same pair still send its row once.
        session.open =
            vec![chart("binance:BTC-USDT", Interval::H1), chart("binance:BTC-USDT", Interval::D1)];
        let snap = snapshot_with(row(5));
        assert_eq!(session.pair_rows(&snap).len(), 1);
        assert!(session.pair_rows(&snap).is_empty());
        assert_eq!(session.pair_rows(&snapshot_with(row(6))).len(), 1);
    }

    #[tokio::test]
    async fn watch_sets_are_capped_and_replace_the_old_set() {
        let (_tx, rx) = watch::channel(Arc::new(snapshot_with(row(1))));
        let mut session = Session::new(rx, None);
        let streams: Vec<CandleStream> = (0..=MAX_CANDLE_STREAMS)
            .map(|i| CandleStream { pair_id: format!("binance:C{i}-USDT"), interval: Interval::H1 })
            .collect();
        let out = session.on_client(Some(ClientMessage::WatchCandlesSet { streams })).await;
        assert!(matches!(
            out.as_slice(),
            [ServerMessage::Error { code: ErrorCode::BadMessage, .. }]
        ));
        // An empty set clears whatever was open.
        session.open = vec![chart("binance:BTC-USDT", Interval::H1)];
        session.on_client(Some(ClientMessage::WatchCandlesSet { streams: vec![] })).await;
        assert!(session.open.is_empty());
    }

    #[tokio::test]
    async fn events_come_from_any_open_feed() {
        let (_tx, rx) = watch::channel(Arc::new(snapshot_with(row(1))));
        let session = Session::new(rx, None);
        let mut open =
            vec![chart("binance:A-USDT", Interval::H1), chart("binance:B-USDT", Interval::M1)];
        // No live watch on either feed: waiting never resolves.
        let waited = tokio::time::timeout(Duration::from_millis(20), next_candle(&mut open)).await;
        assert!(waited.is_err());
        let msg = session.on_candle(0, HubEvent::Reconnected);
        assert!(msg.is_none(), "index into the session's own feeds only");
    }

    #[test]
    fn summary_is_throttled_unless_forced() {
        let (_tx, rx) = watch::channel(Arc::new(Snapshot::default()));
        let mut session = Session::new(rx, None);
        let snap = snapshot_with(row(1));
        assert!(session.summary(&snap, false).is_some());
        assert!(session.summary(&snap, false).is_none(), "same summary, too soon");
        assert!(session.summary(&snap, true).is_some());
        assert!(session.summary(&Snapshot::default(), true).is_none(), "nothing to show yet");
    }
}
