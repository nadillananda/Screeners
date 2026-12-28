//! Screeners server: runs the exchange feeds, the market engine and the
//! HTTP/WebSocket API in one process.

mod alerts;
mod app;
mod auth;
mod candles;
mod config;
mod email;
mod error;
mod metrics;
mod net;
mod outbound;
mod outside;
mod push;
mod routes;
mod shared_views;
mod telemetry;
mod webhooks;
mod writer;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use screeners_core::Exchange;
use screeners_engine::{Engine, EngineConfig};
use screeners_feeds::Venue;
use screeners_feeds::depth::DepthHub;
use screeners_feeds::info::{coingecko, fear_greed};
use screeners_store::Store;
use tokio::sync::{mpsc, watch};

use crate::alerts::Alerts;
use crate::app::{AppState, Services};
use crate::auth::Auth;
use crate::candles::Charts;
use crate::config::Config;
use crate::email::Mailer;
use crate::push::Push;

/// Room for bursts such as the first ticker arrays on connect.
const EVENT_BUFFER: usize = 32_768;
/// Closed candles waiting to be written.
const CANDLE_BUFFER: usize = 20_000;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = Config::from_env().context("reading configuration")?;
    telemetry::init(cfg.log_json);
    for warning in cfg.warnings() {
        tracing::warn!("{warning}");
    }
    tracing::info!(public_url = %cfg.link(""), "public address");

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow::anyhow!("a TLS crypto provider was already installed"))?;

    let store = match &cfg.database_url {
        Some(url) => {
            let store = Store::connect(url).await.context("connecting to PostgreSQL")?;
            store.migrate().await.context("running migrations")?;
            tracing::info!("database ready");
            Some(store)
        }
        None => {
            tracing::warn!("DATABASE_URL not set: saved screens and candle storage are off");
            None
        }
    };

    let venues = cfg
        .exchanges
        .iter()
        .map(|(exchange, venue)| {
            Venue::new(*exchange, venue.clone()).with_context(|| format!("setting up {exchange}"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    tracing::info!(exchanges = ?cfg.exchanges.iter().map(|(e, _)| e.as_str()).collect::<Vec<_>>(), "exchanges");

    let engine_cfg = EngineConfig { interval: cfg.spot.interval, ..EngineConfig::default() };
    let (mut engine, snapshots) = Engine::new(engine_cfg);
    if let (Some(store), true) = (&store, cfg.store_candles) {
        let (tx, rx) = mpsc::channel(CANDLE_BUFFER);
        tokio::spawn(writer::candle_writer(store.clone(), rx));
        engine = engine.with_candle_sink(tx);
    }

    let (events_tx, events_rx) = mpsc::channel(EVENT_BUFFER);
    for venue in &venues {
        tokio::spawn(venue.clone().run(cfg.spot.clone(), events_tx.clone()));
    }
    if let Some(store) = &store {
        outside::restore(store, &events_tx).await;
    }
    let keep = store.clone().map(outside::keeper);
    if let Some(cg) = &cfg.coingecko {
        tracing::info!(key = cg.api_key.is_some(), "market cap from CoinGecko");
        tokio::spawn(coingecko::run(cg.clone(), events_tx.clone(), keep.clone()));
    }
    if let Some(url) = &cfg.fear_greed_url {
        tokio::spawn(fear_greed::run(url.clone(), events_tx.clone(), keep));
    }
    let futures = match &cfg.futures {
        Some(fc) => {
            tracing::info!(exchanges = ?fc.venues.iter().map(|v| v.as_str()).collect::<Vec<_>>(), "futures data");
            let (board_tx, board_rx) = watch::channel(Arc::default());
            let (history, keep) = match &store {
                Some(store) => (
                    outside::open_interest_history(store).await,
                    Some(outside::open_interest_keeper(store.clone())),
                ),
                None => (Vec::new(), None),
            };
            tokio::spawn(screeners_feeds::futures::run(
                fc.clone(),
                events_tx.clone(),
                board_tx,
                history,
                keep,
            ));
            Some(board_rx)
        }
        None => None,
    };
    drop(events_tx);
    tokio::spawn(engine.run(events_rx));

    let charts = (!venues.is_empty()).then(|| Arc::new(Charts::new(&venues, store.clone())));
    let mailer = match (&store, &cfg.smtp_url) {
        (Some(_), Some(url)) => {
            let mailer = Mailer::new(url, &cfg.email_from).context("setting up email sign-in")?;
            tracing::info!(from = %cfg.email_from, "email sign-in on");
            Some(Arc::new(mailer))
        }
        _ => None,
    };
    let (auth, alerts, push) = match &store {
        Some(store) => {
            let auth =
                Auth::new(&cfg.public_url).context("setting up passkeys (check PUBLIC_URL)")?;
            tokio::spawn(sweep_sessions(store.clone()));
            let push =
                Push::load(store, cfg.vapid_private_key.as_deref(), cfg.vapid_subject.clone())
                    .await
                    .context("setting up Web Push (check VAPID_PRIVATE_KEY)")?;
            let push = Arc::new(push);
            let alerts =
                Alerts::spawn(store.clone(), snapshots.clone(), cfg.link(""), Arc::clone(&push));
            (Some(Arc::new(auth)), Some(alerts), Some(push))
        }
        None => (None, None, None),
    };
    let bind = cfg.bind;
    let depth = cfg
        .exchanges
        .iter()
        .find(|(exchange, _)| *exchange == Exchange::Binance)
        .map(|(_, venue)| DepthHub::binance(&venue.ws_url));
    if let Some(addr) = cfg.metrics_addr {
        let exchanges = cfg.exchanges.iter().map(|(e, _)| *e).collect();
        tokio::spawn(metrics::serve(addr, snapshots.clone(), futures.clone(), exchanges));
    }
    let services = Services { store, charts, auth, alerts, push, mailer, depth, futures };
    let router = app::router(AppState::new(cfg, snapshots, services));
    let listener =
        tokio::net::TcpListener::bind(bind).await.with_context(|| format!("binding {bind}"))?;
    tracing::info!(%bind, "listening");

    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

/// Drops expired sessions and sign-in tokens once an hour.
async fn sweep_sessions(store: Store) {
    let mut every = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        every.tick().await;
        match store.delete_expired_sessions().await {
            Ok(n) if n > 0 => tracing::info!(removed = n, "expired sessions removed"),
            Ok(_) => {}
            Err(err) => {
                tracing::warn!(err = %screeners_feeds::ErrorChain(&err), "session sweep failed")
            }
        }
        if let Err(err) = store.delete_expired_email_tokens().await {
            tracing::warn!(err = %screeners_feeds::ErrorChain(&err), "email token sweep failed");
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
