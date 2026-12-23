//! Configuration from environment variables. See `.env.example` for the
//! full list with defaults.

use std::net::SocketAddr;
use std::str::FromStr;

use anyhow::{Context, bail};
use screeners_core::{Exchange, Interval};
use screeners_feeds::VenueConfig;
use screeners_feeds::spot::SpotConfig;
use webauthn_rs::prelude::Url;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub database_url: Option<String>,
    /// Browser origins allowed to call the API and open `/ws`. Empty means
    /// same-origin only.
    pub allowed_origins: Vec<String>,
    /// Read the client IP from `X-Forwarded-For`. Only enable behind a proxy
    /// you control (the bundled Caddy setup does this).
    pub trust_proxy: bool,
    pub max_ws_per_ip: u32,
    pub api_requests_per_minute: u32,
    pub log_json: bool,
    /// Exchanges to connect to, with their hosts.
    pub exchanges: Vec<(Exchange, VenueConfig)>,
    pub spot: SpotConfig,
    /// Write closed 1-minute candles to the database (needs `DATABASE_URL`).
    pub store_candles: bool,
    /// Where people open the app. Passkeys are bound to this origin.
    pub public_url: Url,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let defaults = SpotConfig::default();
        let store_candles: bool = parse("STORE_CANDLES", "true")?;
        let cfg = Self {
            bind: parse("BIND_ADDR", "0.0.0.0:8080")?,
            database_url: var("DATABASE_URL"),
            allowed_origins: list("ALLOWED_ORIGINS"),
            trust_proxy: parse("TRUST_PROXY", "false")?,
            max_ws_per_ip: parse("MAX_WS_PER_IP", "20")?,
            api_requests_per_minute: parse("API_REQUESTS_PER_MINUTE", "120")?,
            log_json: var("LOG_FORMAT").is_some_and(|v| v == "json"),
            exchanges: exchanges()?,
            spot: SpotConfig {
                quotes: Some(list("QUOTE_ASSETS"))
                    .filter(|q| !q.is_empty())
                    .unwrap_or(defaults.quotes),
                top_n: parse("TRACK_TOP_N", "200")?,
                interval: parse::<Interval>("CANDLE_INTERVAL", "1h")?,
                backfill: parse("BACKFILL_BARS", "200")?,
                store_interval: store_candles.then_some(Interval::M1),
            },
            store_candles,
            public_url: parse("PUBLIC_URL", "http://localhost:8080")?,
        };
        if cfg.spot.backfill == 0 || cfg.spot.backfill > 1000 {
            bail!("BACKFILL_BARS must be between 1 and 1000");
        }
        Ok(cfg)
    }
}

/// `EXCHANGES=binance,kraken` plus optional `<NAME>_REST_URL` and
/// `<NAME>_WS_URL` overrides. `BINANCE_ENABLED=false` still turns Binance off.
fn exchanges() -> anyhow::Result<Vec<(Exchange, VenueConfig)>> {
    let mut names = list("EXCHANGES");
    if names.is_empty() {
        names.push("binance".into());
    }
    if var("BINANCE_ENABLED").is_some_and(|v| v == "false") {
        names.retain(|n| !n.eq_ignore_ascii_case("binance"));
    }
    let mut out = Vec::new();
    for name in names {
        let exchange = Exchange::from_str(&name).map_err(anyhow::Error::msg)?;
        let Some(mut venue) = VenueConfig::default_for(exchange) else {
            bail!("{exchange} is not supported yet");
        };
        let prefix = exchange.as_str().to_ascii_uppercase();
        if let Some(url) = var(&format!("{prefix}_REST_URL")) {
            venue.rest_url = url;
        }
        if let Some(url) = var(&format!("{prefix}_WS_URL")) {
            venue.ws_url = url;
        }
        if !out.iter().any(|(e, _)| *e == exchange) {
            out.push((exchange, venue));
        }
    }
    Ok(out)
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn list(name: &str) -> Vec<String> {
    var(name)
        .map(|v| v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect())
        .unwrap_or_default()
}

fn parse<T>(name: &str, default: &str) -> anyhow::Result<T>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    let raw = var(name).unwrap_or_else(|| default.to_string());
    raw.parse::<T>()
        .map_err(|e| anyhow::anyhow!("{e}"))
        .with_context(|| format!("{name}={raw:?} is not valid"))
}
