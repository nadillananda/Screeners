//! `/ws`: live screen results, market summary and chart candles.
//!
//! One task per connection. The task owns a [`Session`] and wakes up on four
//! things: a client message, a new engine snapshot, a candle for the chart
//! the client has open, or the keepalive timer. The snapshot channel only
//! keeps the latest value, so a slow client skips intermediate snapshots
//! instead of building up a backlog.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use screeners_core::{ClientMessage, ErrorCode, Interval, MarketSummary, ServerMessage};
use screeners_engine::{ScreenView, Snapshot};
use screeners_feeds::binance::{HubEvent, KlineHub, KlineWatch};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::app::AppState;
use crate::net::{ConnGuard, client_ip};

const MAX_MESSAGE_BYTES: usize = 16 * 1024;
const KEEPALIVE: Duration = Duration::from_secs(20);
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Client messages allowed per window before they get `rate_limited`.
const MSG_LIMIT: u32 = 10;
const MSG_WINDOW: Duration = Duration::from_secs(5);
/// The summary strip does not need to move faster than this.
const SUMMARY_EVERY: Duration = Duration::from_secs(2);

pub async fn upgrade(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if !origin_allowed(&headers, &state.cfg.allowed_origins) {
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let ip = client_ip(&headers, peer, state.cfg.trust_proxy);
    let Some(guard) = state.ws_limiter.try_acquire(ip) else {
        return (StatusCode::TOO_MANY_REQUESTS, "too many connections").into_response();
    };
    let session = Session::new(state.snapshots.clone(), state.hub.clone());
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .max_frame_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| run(socket, session, guard))
}

/// Blocks cross-site WebSocket hijacking. Browsers always send `Origin`;
/// requests without it come from non-browser clients and are allowed.
fn origin_allowed(headers: &HeaderMap, allowed: &[String]) -> bool {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    if !allowed.is_empty() {
        return allowed.iter().any(|a| a == origin);
    }
    // Same-origin: the origin's host[:port] must equal the Host header.
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin_host = origin.split_once("://").map(|(_, rest)| rest);
    matches!((origin_host, host), (Some(o), Some(h)) if o.eq_ignore_ascii_case(h))
}

/// The chart a client has open.
struct Chart {
    pair_id: String,
    interval: Interval,
    watch: Option<KlineWatch>,
    /// Version of the pair's row the client has: `updated_at` and stale flag.
    sent_row: Option<(i64, bool)>,
}

struct Session {
    snapshots: watch::Receiver<Arc<Snapshot>>,
    hub: Option<KlineHub>,
    view: Option<ScreenView>,
    chart: Option<Chart>,
    summary: Option<(Instant, MarketSummary)>,
}

impl Session {
    fn new(snapshots: watch::Receiver<Arc<Snapshot>>, hub: Option<KlineHub>) -> Self {
        Self { snapshots, hub, view: None, chart: None, summary: None }
    }

    async fn on_client(&mut self, parsed: Option<ClientMessage>) -> Vec<ServerMessage> {
        match parsed {
            None => vec![error(ErrorCode::BadMessage, "could not parse message")],
            Some(ClientMessage::Ping) => vec![ServerMessage::Pong],
            Some(ClientMessage::Unsubscribe) => {
                self.view = None;
                vec![]
            }
            Some(ClientMessage::Subscribe { screen }) => {
                if let Err(err) = screen.validate() {
                    return vec![error(ErrorCode::InvalidScreen, &err.to_string())];
                }
                let snap = self.snapshots.borrow_and_update().clone();
                let mut fresh = ScreenView::new(screen);
                let first = fresh.render(&snap);
                self.view = Some(fresh);
                first.into_iter().collect()
            }
            Some(ClientMessage::UnwatchCandles) => {
                self.chart = None;
                vec![]
            }
            Some(ClientMessage::WatchCandles { pair_id, interval }) => {
                self.watch_candles(pair_id, interval).await
            }
        }
    }

    async fn watch_candles(&mut self, pair_id: String, interval: Interval) -> Vec<ServerMessage> {
        // Drop the old watch first so switching charts never holds two streams.
        self.chart = None;
        let snap = self.snapshots.borrow().clone();
        let Some(pair) = snap.pairs.get(&pair_id) else {
            return vec![error(ErrorCode::UnknownPair, "unknown pair")];
        };
        let Some(hub) = &self.hub else {
            return vec![error(ErrorCode::Unavailable, "live candles are not available")];
        };
        let Some(watch) = hub.watch(&pair.native, interval).await else {
            return vec![error(ErrorCode::Unavailable, "too many charts open right now")];
        };
        self.chart = Some(Chart { pair_id, interval, watch: Some(watch), sent_row: None });
        self.pair_row(&snap).into_iter().collect()
    }

    fn on_snapshot(&mut self, snap: &Snapshot) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        if let Some(msg) = self.view.as_mut().and_then(|v| v.render(snap)) {
            out.push(msg);
        }
        if let Some(msg) = self.pair_row(snap) {
            out.push(msg);
        }
        if let Some(msg) = self.summary(snap, false) {
            out.push(msg);
        }
        out
    }

    fn on_candle(&mut self, event: HubEvent) -> Option<ServerMessage> {
        let chart = self.chart.as_ref()?;
        let (pair_id, interval) = (chart.pair_id.clone(), chart.interval);
        Some(match event {
            HubEvent::Candle { candle, closed } => {
                ServerMessage::Candle { pair_id, interval, candle, closed }
            }
            HubEvent::Reconnected => ServerMessage::ResyncCandles { pair_id, interval },
        })
    }

    /// The watched pair's row, when it changed since the last one sent.
    fn pair_row(&mut self, snap: &Snapshot) -> Option<ServerMessage> {
        let chart = self.chart.as_mut()?;
        let row = snap.rows.iter().find(|r| r.id == chart.pair_id)?;
        let version = (row.updated_at, row.stale);
        if chart.sent_row == Some(version) {
            return None;
        }
        chart.sent_row = Some(version);
        Some(ServerMessage::PairRow { row: row.clone() })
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

async fn run(mut socket: WebSocket, mut session: Session, _guard: ConnGuard) {
    // Reply in JSON if the client speaks JSON (debug builds only).
    let mut json = false;
    let mut last_seen = Instant::now();
    let mut window = (Instant::now(), 0u32);
    let mut keepalive = tokio::time::interval(KEEPALIVE);
    keepalive.reset();

    let first = session.snapshots.borrow().clone();
    let mut outgoing: Vec<ServerMessage> = session.summary(&first, true).into_iter().collect();

    loop {
        for msg in outgoing.drain(..) {
            let Some(frame) = encode(&msg, json) else { continue };
            if socket.send(frame).await.is_err() {
                return;
            }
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
                    vec![error(ErrorCode::RateLimited, "too many messages")]
                } else {
                    session.on_client(parsed).await
                };
            }
            changed = session.snapshots.changed() => {
                if changed.is_err() { break }
                let snap = session.snapshots.borrow_and_update().clone();
                outgoing = session.on_snapshot(&snap);
            }
            event = next_candle(&mut session.chart) => match event {
                Ok(event) => outgoing = session.on_candle(event).into_iter().collect(),
                // A burst outran this client; the next update corrects the bar.
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => {
                    if let Some(chart) = session.chart.as_mut() {
                        chart.watch = None;
                    }
                }
            },
            _ = keepalive.tick() => {
                if last_seen.elapsed() > IDLE_TIMEOUT { break }
                if socket.send(Message::Ping(Bytes::new())).await.is_err() { break }
            }
        }
    }
}

async fn next_candle(chart: &mut Option<Chart>) -> Result<HubEvent, RecvError> {
    match chart.as_mut().and_then(|c| c.watch.as_mut()) {
        Some(watch) => watch.events.recv().await,
        None => std::future::pending().await,
    }
}

fn error(code: ErrorCode, message: &str) -> ServerMessage {
    ServerMessage::Error { code, message: message.to_string() }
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
    use axum::http::HeaderValue;
    use screeners_core::{Exchange, Pair, Row};
    use std::collections::HashMap;

    fn headers(origin: Option<&'static str>, host: &'static str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_static(host));
        if let Some(o) = origin {
            h.insert(header::ORIGIN, HeaderValue::from_static(o));
        }
        h
    }

    #[test]
    fn same_origin_only_by_default() {
        assert!(origin_allowed(
            &headers(Some("https://screeners.example"), "screeners.example"),
            &[]
        ));
        assert!(!origin_allowed(&headers(Some("https://evil.example"), "screeners.example"), &[]));
        assert!(origin_allowed(&headers(None, "screeners.example"), &[]));
    }

    #[test]
    fn explicit_allow_list() {
        let allowed = vec!["http://localhost:5173".to_string()];
        assert!(origin_allowed(
            &headers(Some("http://localhost:5173"), "localhost:8080"),
            &allowed
        ));
        assert!(!origin_allowed(
            &headers(Some("http://localhost:3000"), "localhost:8080"),
            &allowed
        ));
    }

    fn snapshot_with(row: Row) -> Snapshot {
        let pair = Pair {
            exchange: Exchange::Binance,
            base: row.base.clone(),
            quote: row.quote.clone(),
            native: format!("{}{}", row.base, row.quote),
        };
        let summary = screeners_core::summarize(std::slice::from_ref(&row));
        Snapshot {
            seq: 1,
            pairs: Arc::new(HashMap::from([(row.id.clone(), pair)])),
            rows: vec![row],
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
            change_24h_pct: 1.0,
            quote_volume_24h: 1.0,
            rsi14: None,
            ema20_dist_pct: None,
            ema50_dist_pct: None,
            atr14_pct: None,
            rel_volume: None,
            stale: false,
            updated_at,
        }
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

    #[test]
    fn pair_row_is_sent_once_per_version() {
        let (_tx, rx) = watch::channel(Arc::new(Snapshot::default()));
        let mut session = Session::new(rx, None);
        session.chart = Some(Chart {
            pair_id: "binance:BTC-USDT".into(),
            interval: Interval::H1,
            watch: None,
            sent_row: None,
        });
        let snap = snapshot_with(row(5));
        assert!(session.pair_row(&snap).is_some());
        assert!(session.pair_row(&snap).is_none());
        assert!(session.pair_row(&snapshot_with(row(6))).is_some());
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
