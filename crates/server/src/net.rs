//! Client identity and abuse limits: client IP, per-IP request rate and
//! per-IP WebSocket connection caps.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::app::AppState;
use crate::error::ApiError;

/// Above this many tracked IPs, stale entries are swept on the next call.
const SWEEP_AT: usize = 10_000;

/// Client IP. With `trust_proxy`, uses the last `X-Forwarded-For` entry,
/// which is the address our own proxy saw. Earlier entries are set by the
/// client and cannot be trusted.
pub fn client_ip(headers: &HeaderMap, peer: SocketAddr, trust_proxy: bool) -> IpAddr {
    if trust_proxy {
        let forwarded = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .and_then(|v| v.trim().parse().ok());
        if let Some(ip) = forwarded {
            return ip;
        }
    }
    peer.ip()
}

/// Fixed-window counter per IP.
pub struct RateLimiter {
    limit: u32,
    window: Duration,
    hits: Mutex<HashMap<IpAddr, (Instant, u32)>>,
}

impl RateLimiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self { limit, window, hits: Mutex::new(HashMap::new()) }
    }

    pub fn allow(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let mut hits = self.hits.lock().unwrap_or_else(PoisonError::into_inner);
        if hits.len() > SWEEP_AT {
            hits.retain(|_, (start, _)| now.duration_since(*start) < self.window);
        }
        let entry = hits.entry(ip).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        entry.1 += 1;
        entry.1 <= self.limit
    }
}

pub async fn rate_limit(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let ip = client_ip(req.headers(), peer, state.cfg.trust_proxy);
    if state.api_limiter.allow(ip) {
        next.run(req).await
    } else {
        ApiError::RateLimited.into_response()
    }
}

/// Browsers always send `Origin` on WebSocket upgrades and on cross-site
/// writes. Requests without it come from non-browser clients. `allowed` is
/// `Config::trusted_origins`: the configured origins plus `PUBLIC_URL`.
pub fn origin_allowed(headers: &HeaderMap, allowed: &[String]) -> bool {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    if !allowed.is_empty() && allowed.iter().any(|a| a == origin) {
        return true;
    }
    // Same-origin: the origin's host[:port] must equal the Host header.
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin_host = origin.split_once("://").map(|(_, rest)| rest);
    matches!((origin_host, host), (Some(o), Some(h)) if o.eq_ignore_ascii_case(h))
}

/// CSRF guard for state-changing API calls. A write must come from an
/// allowed origin; a write that carries the session cookie but no `Origin`
/// at all is refused too, since browsers always send one.
pub async fn same_origin_writes(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if !safe {
        let headers = req.headers();
        let has_origin = headers.contains_key(header::ORIGIN);
        let has_session = headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .any(|c| c.contains(crate::auth::SESSION_COOKIE));
        if !origin_allowed(headers, &state.cfg.trusted_origins) || (has_session && !has_origin) {
            return ApiError::Forbidden.into_response();
        }
    }
    next.run(req).await
}

/// Stricter per-IP limit for sign-up and sign-in.
pub async fn auth_rate_limit(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let ip = client_ip(req.headers(), peer, state.cfg.trust_proxy);
    if state.auth_limiter.allow(ip) {
        next.run(req).await
    } else {
        ApiError::RateLimited.into_response()
    }
}

/// Caps open WebSocket connections per IP.
pub struct ConnLimiter {
    max: u32,
    open: Mutex<HashMap<IpAddr, u32>>,
}

/// Releases the slot when the connection ends.
pub struct ConnGuard {
    limiter: Arc<ConnLimiter>,
    ip: IpAddr,
}

impl ConnLimiter {
    pub fn new(max: u32) -> Self {
        Self { max, open: Mutex::new(HashMap::new()) }
    }

    pub fn try_acquire(self: &Arc<Self>, ip: IpAddr) -> Option<ConnGuard> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let count = open.entry(ip).or_insert(0);
        if *count >= self.max {
            return None;
        }
        *count += 1;
        Some(ConnGuard { limiter: Arc::clone(self), ip })
    }
}

impl Drop for ConnGuard {
    fn drop(&mut self) {
        let mut open = self.limiter.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = open.get_mut(&self.ip) {
            *count -= 1;
            if *count == 0 {
                open.remove(&self.ip);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IP: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, 1));

    #[test]
    fn rate_limiter_blocks_after_limit() {
        let rl = RateLimiter::new(2, Duration::from_secs(60));
        assert!(rl.allow(IP));
        assert!(rl.allow(IP));
        assert!(!rl.allow(IP));
    }

    #[test]
    fn conn_guard_frees_slot() {
        let cl = Arc::new(ConnLimiter::new(1));
        let guard = cl.try_acquire(IP);
        assert!(guard.is_some());
        assert!(cl.try_acquire(IP).is_none());
        drop(guard);
        assert!(cl.try_acquire(IP).is_some());
    }

    fn origin_headers(origin: Option<&'static str>, host: &'static str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, axum::http::HeaderValue::from_static(host));
        if let Some(o) = origin {
            h.insert(header::ORIGIN, axum::http::HeaderValue::from_static(o));
        }
        h
    }

    #[test]
    fn same_origin_only_by_default() {
        assert!(origin_allowed(&origin_headers(Some("https://s.example"), "s.example"), &[]));
        assert!(!origin_allowed(&origin_headers(Some("https://evil.example"), "s.example"), &[]));
        assert!(origin_allowed(&origin_headers(None, "s.example"), &[]));
    }

    #[test]
    fn explicit_allow_list() {
        let allowed = vec!["http://localhost:5173".to_string()];
        assert!(origin_allowed(
            &origin_headers(Some("http://localhost:5173"), "localhost:8080"),
            &allowed
        ));
        assert!(!origin_allowed(
            &origin_headers(Some("http://localhost:3000"), "localhost:8080"),
            &allowed
        ));
    }

    #[test]
    fn forwarded_for_uses_last_hop() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "1.2.3.4, 10.0.0.1".parse().unwrap_or_else(|_| panic!()));
        let peer: SocketAddr = "172.16.0.2:5000".parse().unwrap_or_else(|_| panic!());
        assert_eq!(client_ip(&headers, peer, true), IP);
        assert_eq!(client_ip(&headers, peer, false), peer.ip());
    }
}
