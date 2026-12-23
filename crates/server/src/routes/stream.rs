//! `/ws`: live screen results.
//!
//! One task per connection. The task owns a `ScreenView` and wakes up on
//! three things: a client message, a new engine snapshot, or the keepalive
//! timer. Because the snapshot channel only keeps the latest value, a slow
//! client skips intermediate snapshots instead of building up a backlog.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use screeners_core::{ClientMessage, ErrorCode, ServerMessage};
use screeners_engine::{ScreenView, Snapshot};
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
    let snapshots = state.snapshots.clone();
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .max_frame_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| session(socket, snapshots, guard))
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

async fn session(
    mut socket: WebSocket,
    mut snapshots: watch::Receiver<Arc<Snapshot>>,
    _guard: ConnGuard,
) {
    let mut view: Option<ScreenView> = None;
    // Reply in JSON if the client speaks JSON (debug builds only).
    let mut json = false;
    let mut last_seen = Instant::now();
    let mut window = (Instant::now(), 0u32);
    let mut keepalive = tokio::time::interval(KEEPALIVE);
    keepalive.reset();

    loop {
        let outgoing = tokio::select! {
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
                if window.1 > MSG_LIMIT {
                    Some(error(ErrorCode::RateLimited, "too many messages"))
                } else {
                    handle(parsed, &mut view, &mut snapshots)
                }
            }
            changed = snapshots.changed() => {
                if changed.is_err() { break }
                let snap = snapshots.borrow_and_update().clone();
                view.as_mut().and_then(|v| v.render(&snap))
            }
            _ = keepalive.tick() => {
                if last_seen.elapsed() > IDLE_TIMEOUT { break }
                if socket.send(Message::Ping(Bytes::new())).await.is_err() { break }
                None
            }
        };

        if let Some(msg) = outgoing {
            let Some(frame) = encode(&msg, json) else { continue };
            if socket.send(frame).await.is_err() {
                break;
            }
        }
    }
}

fn handle(
    parsed: Option<ClientMessage>,
    view: &mut Option<ScreenView>,
    snapshots: &mut watch::Receiver<Arc<Snapshot>>,
) -> Option<ServerMessage> {
    match parsed {
        None => Some(error(ErrorCode::BadMessage, "could not parse message")),
        Some(ClientMessage::Ping) => Some(ServerMessage::Pong),
        Some(ClientMessage::Unsubscribe) => {
            *view = None;
            None
        }
        Some(ClientMessage::Subscribe { screen }) => {
            if let Err(err) = screen.validate() {
                return Some(error(ErrorCode::InvalidScreen, &err.to_string()));
            }
            let snap = snapshots.borrow_and_update().clone();
            let mut fresh = ScreenView::new(screen);
            let first = fresh.render(&snap);
            *view = Some(fresh);
            first
        }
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
}
