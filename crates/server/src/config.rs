//! Configuration from environment variables. See `.env.example` for the
//! full list with defaults.

use std::net::SocketAddr;
use std::str::FromStr;

use anyhow::{Context, bail};
use screeners_core::Interval;
use screeners_feeds::binance::BinanceConfig;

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
    pub binance_enabled: bool,
    pub binance: BinanceConfig,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let defaults = BinanceConfig::default();
        let cfg = Self {
            bind: parse("BIND_ADDR", "0.0.0.0:8080")?,
            database_url: var("DATABASE_URL"),
            allowed_origins: list("ALLOWED_ORIGINS"),
            trust_proxy: parse("TRUST_PROXY", "false")?,
            max_ws_per_ip: parse("MAX_WS_PER_IP", "20")?,
            api_requests_per_minute: parse("API_REQUESTS_PER_MINUTE", "120")?,
            log_json: var("LOG_FORMAT").is_some_and(|v| v == "json"),
            binance_enabled: parse("BINANCE_ENABLED", "true")?,
            binance: BinanceConfig {
                rest_url: var("BINANCE_REST_URL").unwrap_or(defaults.rest_url),
                ws_url: var("BINANCE_WS_URL").unwrap_or(defaults.ws_url),
                quotes: Some(list("QUOTE_ASSETS"))
                    .filter(|q| !q.is_empty())
                    .unwrap_or(defaults.quotes),
                top_n: parse("TRACK_TOP_N", "200")?,
                interval: parse::<Interval>("CANDLE_INTERVAL", "1h")?,
                backfill: parse("BACKFILL_BARS", "200")?,
            },
        };
        if cfg.binance.backfill == 0 || cfg.binance.backfill > 1000 {
            bail!("BACKFILL_BARS must be between 1 and 1000");
        }
        Ok(cfg)
    }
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
