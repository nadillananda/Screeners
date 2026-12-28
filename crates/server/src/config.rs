//! Configuration from environment variables. See `.env.example` for the
//! full list with defaults.

use std::net::SocketAddr;
use std::str::FromStr;

use anyhow::{Context, bail};
use screeners_core::{Exchange, Interval};
use screeners_feeds::VenueConfig;
use screeners_feeds::futures::FuturesConfig;
use screeners_feeds::info::coingecko::CoinGeckoConfig;
use screeners_feeds::info::fear_greed;
use screeners_feeds::spot::SpotConfig;
use webauthn_rs::prelude::Url;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub database_url: Option<String>,
    /// Other sites' origins allowed to call the API and open `/ws` (they
    /// also get CORS headers). The app's own address is always allowed.
    pub allowed_origins: Vec<String>,
    /// `allowed_origins` plus the origin of `public_url`: whose writes and
    /// WebSocket upgrades are accepted, besides plain same-origin requests.
    pub trusted_origins: Vec<String>,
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
    /// Where people open the app, e.g. `https://screeners.example.com`.
    /// Passkeys, Web Push, links in webhooks and the origin check all use it.
    pub public_url: Url,
    /// VAPID private key (base64url, 32 bytes). Unset: made once and kept
    /// in the database.
    pub vapid_private_key: Option<String>,
    /// Contact sent to push services: `VAPID_SUBJECT`, else `PUBLIC_URL`
    /// when it is https, else a placeholder address for local use.
    pub vapid_subject: String,
    /// SMTP server for email sign-in, e.g. `smtps://user:pass@smtp.example.com`.
    /// Unset: email sign-in is off.
    pub smtp_url: Option<String>,
    /// Sender of sign-in emails. Defaults to `Screeners <no-reply@HOST>`
    /// with the host of `PUBLIC_URL`.
    pub email_from: String,
    /// Market cap and global numbers from CoinGecko. `COINGECKO=off` turns
    /// it off; `COINGECKO_API_KEY` adds a free demo key (ADR 0018).
    pub coingecko: Option<CoinGeckoConfig>,
    /// Where to read the Fear & Greed Index. `FEAR_GREED=off` turns it off.
    pub fear_greed_url: Option<String>,
    /// Futures data (funding, open interest, long/short, liquidations).
    /// `FUTURES_EXCHANGES` picks the exchanges (all four by default);
    /// `FUTURES=off` turns it off.
    pub futures: Option<FuturesConfig>,
    /// Where to serve Prometheus metrics, e.g. `0.0.0.0:9100`. Keep it off
    /// the public proxy. Unset turns metrics off.
    pub metrics_addr: Option<SocketAddr>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let defaults = SpotConfig::default();
        let store_candles: bool = parse("STORE_CANDLES", "true")?;
        let public_url = public_url()?;
        let allowed_origins = list("ALLOWED_ORIGINS");
        let mut trusted_origins = allowed_origins.clone();
        trusted_origins.push(public_url.origin().ascii_serialization());
        let cfg = Self {
            bind: parse("BIND_ADDR", "0.0.0.0:8080")?,
            database_url: var("DATABASE_URL"),
            allowed_origins,
            trusted_origins,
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
                minute_backfill: defaults.minute_backfill,
                polled: if var("EXTRA_TIMEFRAMES").is_some_and(|v| v == "off") {
                    Vec::new()
                } else {
                    defaults.polled
                },
            },
            store_candles,
            vapid_private_key: var("VAPID_PRIVATE_KEY"),
            vapid_subject: var("VAPID_SUBJECT").unwrap_or_else(|| {
                if public_url.scheme() == "https" {
                    public_url.origin().ascii_serialization()
                } else {
                    "mailto:screeners@localhost".into()
                }
            }),
            smtp_url: var("SMTP_URL"),
            email_from: var("EMAIL_FROM").unwrap_or_else(|| {
                format!("Screeners <no-reply@{}>", public_url.host_str().unwrap_or("localhost"))
            }),
            coingecko: (var("COINGECKO").as_deref() != Some("off")).then(|| CoinGeckoConfig {
                base_url: var("COINGECKO_URL")
                    .unwrap_or_else(|| CoinGeckoConfig::default().base_url),
                api_key: var("COINGECKO_API_KEY"),
                ..CoinGeckoConfig::default()
            }),
            fear_greed_url: (var("FEAR_GREED").as_deref() != Some("off")).then(|| {
                var("FEAR_GREED_URL").unwrap_or_else(|| fear_greed::DEFAULT_URL.to_string())
            }),
            metrics_addr: var("METRICS_ADDR")
                .map(|v| v.parse().with_context(|| format!("METRICS_ADDR `{v}` is not host:port")))
                .transpose()?,
            futures: match var("FUTURES").as_deref() {
                Some("off") => None,
                _ => Some(futures_config()?),
            },
            public_url,
        };
        if !(cfg.vapid_subject.starts_with("mailto:") || cfg.vapid_subject.starts_with("https://"))
        {
            bail!("VAPID_SUBJECT must start with mailto: or https://");
        }
        if cfg.spot.backfill == 0 || cfg.spot.backfill > 1000 {
            bail!("BACKFILL_BARS must be between 1 and 1000");
        }
        Ok(cfg)
    }

    /// An absolute link into the app, e.g. `link("/?chart=binance:BTC-USDT")`.
    pub fn link(&self, path_and_query: &str) -> String {
        format!("{}{path_and_query}", self.public_url.origin().ascii_serialization())
    }

    /// True when `PUBLIC_URL` is a local address (`localhost`, a loopback IP
    /// or a `.localhost` name), where browsers treat plain http as secure.
    pub fn local(&self) -> bool {
        is_local(&self.public_url)
    }

    /// Settings that work but probably are not what the operator wants.
    pub fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.public_url.scheme() == "http" && !self.local() {
            out.push(format!(
                "PUBLIC_URL={} is plain http on a non-local host. Browsers only allow \
                 passkeys, push notifications and secure cookies on https (or localhost).",
                self.public_url.origin().ascii_serialization()
            ));
        }
        out
    }
}

/// `PUBLIC_URL`: only a scheme, host and optional port. The app is always
/// served from the root of that address.
fn public_url() -> anyhow::Result<Url> {
    check_public_url(parse("PUBLIC_URL", "http://localhost:8080")?)
}

fn check_public_url(url: Url) -> anyhow::Result<Url> {
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        bail!("PUBLIC_URL must start with https:// (or http:// for local use) and name a host");
    }
    if url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        bail!(
            "PUBLIC_URL must be only the site address, like https://screeners.example.com, \
             with no path or query"
        );
    }
    Ok(url)
}

fn is_local(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(d)) => d == "localhost" || d.ends_with(".localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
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

fn futures_config() -> anyhow::Result<FuturesConfig> {
    let venues = match var("FUTURES_EXCHANGES") {
        Some(list) => list
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.parse().map_err(anyhow::Error::msg))
            .collect::<anyhow::Result<Vec<_>>>()?,
        None => screeners_core::PerpVenue::ALL.to_vec(),
    };
    let mut cfg = FuturesConfig::new(venues);
    for (name, slot) in [
        ("BINANCE_FUTURES_REST", &mut cfg.binance_rest),
        ("BINANCE_FUTURES_WS", &mut cfg.binance_ws),
        ("BYBIT_FUTURES_REST", &mut cfg.bybit_rest),
        ("BYBIT_FUTURES_WS", &mut cfg.bybit_ws),
        ("OKX_FUTURES_REST", &mut cfg.okx_rest),
        ("OKX_FUTURES_WS", &mut cfg.okx_ws),
        ("HYPERLIQUID_URL", &mut cfg.hyperliquid),
    ] {
        if let Some(v) = var(name) {
            *slot = v.trim_end_matches('/').to_string();
        }
    }
    Ok(cfg)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn url(raw: &str) -> Url {
        Url::parse(raw).unwrap_or_else(|e| panic!("{raw}: {e}"))
    }

    #[test]
    fn public_url_is_only_an_address() {
        for ok in ["https://screeners.example.com", "http://localhost:8088", "https://a.b:8443/"] {
            assert!(check_public_url(url(ok)).is_ok(), "{ok}");
        }
        for bad in [
            "https://screeners.example.com/app",
            "https://screeners.example.com/?x=1",
            "https://user@screeners.example.com",
            "ftp://screeners.example.com",
        ] {
            assert!(check_public_url(url(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn local_addresses() {
        for local in [
            "http://localhost:8080",
            "http://127.0.0.1",
            "http://[::1]:5173",
            "http://app.localhost",
        ] {
            assert!(is_local(&url(local)), "{local}");
        }
        for remote in
            ["http://192.168.1.5", "https://screeners.example.com", "http://localhost.example.com"]
        {
            assert!(!is_local(&url(remote)), "{remote}");
        }
    }
}
