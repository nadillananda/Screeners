use std::sync::Arc;
use std::time::Duration;

use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::routing::{get, post};
use axum::{Router, middleware};
use screeners_core::FuturesBoard;
use screeners_engine::Snapshot;
use screeners_feeds::depth::DepthHub;
use screeners_store::Store;
use tokio::sync::watch;
use tower::ServiceBuilder;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::alerts::Alerts;
use crate::auth::Auth;
use crate::candles::Charts;
use crate::config::Config;
use crate::email::Mailer;
use crate::net::{self, ConnLimiter, RateLimiter};
use crate::push::Push;
use crate::routes::email::EmailLimiter;
use crate::routes::{
    alerts, auth, candles, email, futures, health, market, me, push, screens, stream,
};

/// Synced drawings for one coin are the largest bodies.
const MAX_BODY_BYTES: usize = 64 * 1024;
/// Sign-up and sign-in attempts per IP per minute.
const AUTH_PER_MINUTE: u32 = 20;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub snapshots: watch::Receiver<Arc<Snapshot>>,
    pub store: Option<Store>,
    /// Chart history and live candles. `None` when no exchange is enabled.
    pub charts: Option<Arc<Charts>>,
    /// Passkey accounts. `None` without a database.
    pub auth: Option<Arc<Auth>>,
    /// Alert engine. `None` without a database.
    pub alerts: Option<Arc<Alerts>>,
    /// Web Push delivery. `None` without a database.
    pub push: Option<Arc<Push>>,
    /// Email sign-in. `None` without `SMTP_URL` or a database.
    pub mailer: Option<Arc<Mailer>>,
    /// Live order books and trades (Binance only).
    pub depth: Option<DepthHub>,
    /// Funding, open interest, long/short and liquidations. `None` with
    /// `FUTURES=off`.
    pub futures: Option<watch::Receiver<Arc<FuturesBoard>>>,
    /// Screen updates computed once per distinct screen.
    pub shared_views: Arc<crate::shared_views::SharedViews>,
    pub email_limiter: Arc<EmailLimiter>,
    pub api_limiter: Arc<RateLimiter>,
    pub auth_limiter: Arc<RateLimiter>,
    pub ws_limiter: Arc<ConnLimiter>,
}

/// The parts that only exist with a database or the right settings.
#[derive(Default)]
pub struct Services {
    pub store: Option<Store>,
    pub charts: Option<Arc<Charts>>,
    pub auth: Option<Arc<Auth>>,
    pub alerts: Option<Arc<Alerts>>,
    pub push: Option<Arc<Push>>,
    pub mailer: Option<Arc<Mailer>>,
    /// Live order books and trades (Binance only).
    pub depth: Option<DepthHub>,
    pub futures: Option<watch::Receiver<Arc<FuturesBoard>>>,
}

impl AppState {
    pub fn new(cfg: Config, snapshots: watch::Receiver<Arc<Snapshot>>, services: Services) -> Self {
        let Services { store, charts, auth, alerts, push, mailer, depth, futures } = services;
        Self {
            charts,
            auth,
            alerts,
            push,
            mailer,
            depth,
            futures,
            shared_views: Arc::default(),
            email_limiter: Arc::new(EmailLimiter::default()),
            auth_limiter: Arc::new(RateLimiter::new(AUTH_PER_MINUTE, Duration::from_secs(60))),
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
        .route("/coins/{base}", get(market::coin))
        .route("/presets", get(market::presets))
        .route("/futures", get(futures::board))
        .route("/futures/open-interest/{base}", get(futures::open_interest))
        .route("/candles", get(candles::list))
        .route("/screens", post(screens::create))
        .route("/screens/{slug}", get(screens::get))
        // Read on every page load, so it is kept out of the sign-in limit.
        .route("/auth/methods", get(email::methods))
        .nest("/auth", auth_routes(&state))
        .route("/session", get(me::session))
        .route("/me", get(me::get).patch(me::rename).delete(me::delete))
        .route("/me/sign-out-everywhere", post(me::sign_out_everywhere))
        .route("/me/passkeys/start", post(me::passkey_start))
        .route("/me/passkeys/finish", post(me::passkey_finish))
        .route("/me/passkeys/{id}", axum::routing::delete(me::passkey_delete))
        .route("/me/data", get(me::data_keys))
        .route("/me/data/{key}", get(me::data_get).put(me::data_put).delete(me::data_delete))
        .route("/me/screens", get(me::screens))
        .route("/me/screens/{slug}", axum::routing::delete(me::screen_delete))
        .route("/me/alerts", get(alerts::list).post(alerts::create))
        .route("/me/alerts/events", get(alerts::events))
        .route("/me/alerts/{id}", axum::routing::patch(alerts::update).delete(alerts::delete))
        .route("/push/key", get(push::key))
        .route("/me/push", get(push::list).post(push::add).delete(push::remove_endpoint))
        .route("/me/push/test", post(push::test))
        .route("/me/push/{id}", axum::routing::delete(push::remove))
        .route("/me/email", post(email::add).delete(email::remove))
        .route("/me/email/verify", post(email::verify))
        .layer(middleware::from_fn_with_state(state.clone(), net::same_origin_writes))
        .layer(middleware::from_fn_with_state(state.clone(), net::rate_limit))
        // Inside compression, so it reads plain bodies. The outer copy below
        // covers answers made outside this router (413, 408, other paths).
        .layer(middleware::from_fn(crate::error::api_json_errors))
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
        // Inside CORS so error bodies still get its headers. Answers from the
        // API router arrive here as JSON already (and maybe compressed), so
        // they pass through untouched.
        .layer(middleware::from_fn(crate::error::json_errors))
        .layer(cors)
        .with_state(state)
}

fn auth_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        .route("/register/start", post(auth::register_start))
        .route("/register/finish", post(auth::register_finish))
        .route("/login/start", post(auth::login_start))
        .route("/login/finish", post(auth::login_finish))
        .route("/logout", post(auth::logout))
        .route("/email/start", post(email::start))
        .route("/email/finish", post(email::finish))
        .layer(middleware::from_fn_with_state(state.clone(), net::auth_rate_limit))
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
