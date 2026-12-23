//! Screeners server: runs the exchange feeds, the market engine and the
//! HTTP/WebSocket API in one process.

mod app;
mod candles;
mod config;
mod error;
mod net;
mod routes;
mod telemetry;

use std::net::SocketAddr;

use anyhow::Context;
use screeners_engine::{Engine, EngineConfig};
use screeners_feeds::Feed;
use screeners_feeds::binance::{Binance, BinanceRest, KlineHub};
use screeners_store::Store;
use tokio::sync::mpsc;

use crate::app::AppState;
use crate::candles::CandleService;
use crate::config::Config;

/// Room for bursts such as the first ticker array on connect.
const EVENT_BUFFER: usize = 16_384;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = Config::from_env().context("reading configuration")?;
    telemetry::init(cfg.log_json);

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
            tracing::warn!("DATABASE_URL not set: saved screens are disabled");
            None
        }
    };

    let (engine, snapshots) = Engine::new(EngineConfig::default());
    let (events_tx, events_rx) = mpsc::channel(EVENT_BUFFER);
    let mut charts = None;
    if cfg.binance_enabled {
        let feed = Binance::new(cfg.binance.clone()).context("building Binance client")?;
        tokio::spawn(feed.run(events_tx.clone()));
        let rest =
            BinanceRest::new(cfg.binance.rest_url.clone()).context("building chart client")?;
        charts = Some((CandleService::new(rest), KlineHub::spawn(cfg.binance.ws_url.clone())));
    }
    drop(events_tx);
    tokio::spawn(engine.run(events_rx));

    let bind = cfg.bind;
    let router = app::router(AppState::new(cfg, snapshots, store, charts));
    let listener =
        tokio::net::TcpListener::bind(bind).await.with_context(|| format!("binding {bind}"))?;
    tracing::info!(%bind, "listening");

    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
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
