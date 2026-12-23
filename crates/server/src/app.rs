use std::sync::Arc;
use std::time::Duration;

use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::routing::{get, post};
use axum::{Router, middleware};
use screeners_engine::Snapshot;
use screeners_feeds::binance::KlineHub;
use screeners_store::Store;
use tokio::sync::watch;
use tower::ServiceBuilder;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::candles::CandleService;
use crate::config::Config;
use crate::net::{self, ConnLimiter, RateLimiter};
use crate::routes::{candles, health, market, screens, stream};

const MAX_BODY_BYTES: usize = 32 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub snapshots: watch::Receiver<Arc<Snapshot>>,
    pub store: Option<Store>,
    /// Chart history and live candles. `None` when no feed is enabled.
    pub candles: Option<Arc<CandleService>>,
    pub hub: Option<KlineHub>,
    pub api_limiter: Arc<RateLimiter>,
    pub ws_limiter: Arc<ConnLimiter>,
}

impl AppState {
    pub fn new(
        cfg: Config,
        snapshots: watch::Receiver<Arc<Snapshot>>,
        store: Option<Store>,
        charts: Option<(CandleService, KlineHub)>,
    ) -> Self {
        let (candles, hub) = match charts {
            Some((service, hub)) => (Some(Arc::new(service)), Some(hub)),
            None => (None, None),
        };
        Self {
            candles,
            hub,
            api_limiter: Arc::new(RateLimiter::new(
                cfg.api_requests_per_minute,
                Duration::from_secs(60),
            )),
            ws_limiter: Arc::new(ConnLimiter::new(cfg.max_ws_per_ip)),
            cfg: Arc::new(cfg),
            snapshots,
            store,
        }
    }
}

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/symbols", get(market::symbols))
        .route("/presets", get(market::presets))
        .route("/candles", get(candles::list))
        .route("/screens", post(screens::create))
        .route("/screens/{slug}", get(screens::get))
        .layer(middleware::from_fn_with_state(state.clone(), net::rate_limit))
        // JSON only. Kept off `/ws` so the upgrade response is never wrapped.
        .layer(CompressionLayer::new());

    let cors = cors_layer(&state.cfg.allowed_origins);

    // Probes stay out of the trace layer: a 503 from `/readyz` during startup
    // is expected and should not show up as an error every few seconds.
    let probes =
        Router::new().route("/healthz", get(health::live)).route("/readyz", get(health::ready));

    let traced = Router::new()
        .route("/ws", get(stream::upgrade))
        .nest("/api/v1", api)
        .layer(TraceLayer::new_for_http());

    probes
        .merge(traced)
        .layer(
            ServiceBuilder::new()
                .layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
                .layer(security_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
                .layer(security_header(header::X_FRAME_OPTIONS, "DENY"))
                .layer(security_header(header::REFERRER_POLICY, "no-referrer"))
                .layer(security_header(
                    header::CONTENT_SECURITY_POLICY,
                    "default-src 'none'; frame-ancestors 'none'",
                ))
                .layer(security_header(
                    HeaderName::from_static("cross-origin-resource-policy"),
                    "same-site",
                ))
                // Innermost so it wraps the plain axum body.
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::REQUEST_TIMEOUT,
                    REQUEST_TIMEOUT,
                )),
        )
        .layer(cors)
        .with_state(state)
}

fn security_header(name: HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}

/// With no configured origins, no CORS headers are sent and browsers only
/// allow same-origin calls.
fn cors_layer(origins: &[String]) -> CorsLayer {
    let allowed: Vec<HeaderValue> = origins.iter().filter_map(|o| o.parse().ok()).collect();
    if allowed.is_empty() {
        return CorsLayer::new();
    }
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed))
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE])
        .max_age(Duration::from_secs(600))
}
