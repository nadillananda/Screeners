//! Checks the futures adapters against the real exchanges.
//!
//! ```sh
//! cargo run -p screeners-feeds --example futures_check -- binance bybit okx hyperliquid
//! ```
//!
//! For each exchange it reads funding and open interest for every perpetual
//! and long/short for BTC and ETH, and checks that BTC is there with a sane
//! funding rate and mark price. Exit code 1 means an adapter reached an
//! exchange but could not read its data, which is a bug. Network blocks and
//! regional refusals (403, 451) are reported but do not fail the run.

use std::fmt::Write as _;
use std::time::Duration;

use screeners_core::{PerpStat, PerpVenue};
use screeners_feeds::futures::{binance, bybit, hyperliquid, okx};
use screeners_feeds::{ErrorChain, FeedError};

enum Verdict {
    Ok(String),
    Blocked(String),
    Broken(String),
}

#[tokio::main]
async fn main() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let names: Vec<String> = std::env::args().skip(1).collect();
    let names = if names.is_empty() { vec!["hyperliquid".into()] } else { names };
    let http = match reqwest::Client::builder().timeout(Duration::from_secs(30)).build() {
        Ok(http) => http,
        Err(err) => {
            eprintln!("client: {err}");
            std::process::exit(2);
        }
    };
    let mut report = String::from("| Exchange | Result | Details |\n|---|---|---|\n");
    let mut broken = false;
    for name in names {
        let verdict = match name.parse::<PerpVenue>() {
            Ok(venue) => check(&http, venue).await,
            Err(err) => Verdict::Broken(err),
        };
        let (result, details) = match verdict {
            Verdict::Ok(d) => ("ok", d),
            Verdict::Blocked(d) => ("not reachable from here", d),
            Verdict::Broken(d) => {
                broken = true;
                ("BROKEN", d)
            }
        };
        let _ = writeln!(report, "| {name} | {result} | {} |", details.replace('|', "/"));
    }
    println!("{report}");
    if let Ok(path) = std::env::var("GITHUB_STEP_SUMMARY") {
        let _ = std::fs::OpenOptions::new().append(true).open(path).and_then(|mut f| {
            std::io::Write::write_all(&mut f, format!("## Futures\n\n{report}").as_bytes())
        });
    }
    if broken {
        std::process::exit(1);
    }
}

async fn check(http: &reqwest::Client, venue: PerpVenue) -> Verdict {
    let top = vec!["BTC".to_string(), "ETH".to_string()];
    let stats = match venue {
        PerpVenue::Binance => binance::stats(http, binance::DEFAULT_REST, &top).await,
        PerpVenue::Bybit => bybit::stats(http, bybit::DEFAULT_REST).await,
        PerpVenue::Okx => okx::stats(http, okx::DEFAULT_REST, &top).await,
        PerpVenue::Hyperliquid => {
            hyperliquid::stats(http, hyperliquid::DEFAULT_URL).await.map(|(own, _)| own)
        }
    };
    let stats = match stats {
        Ok(stats) => stats,
        Err(err) => return classify(&err),
    };
    let Some(btc) = stats.iter().find(|s| s.base == "BTC") else {
        return Verdict::Broken(format!("{} perpetuals but no BTC", stats.len()));
    };
    if let Some(problem) = insane(btc) {
        return Verdict::Broken(problem);
    }
    let long_short = match venue {
        PerpVenue::Binance => binance::long_short(http, binance::DEFAULT_REST, &top).await,
        PerpVenue::Bybit => bybit::long_short(http, bybit::DEFAULT_REST, &top).await,
        PerpVenue::Okx => okx::long_short(http, okx::DEFAULT_REST, &top).await,
        PerpVenue::Hyperliquid => Ok(Vec::new()),
    };
    let ls = match long_short {
        Ok(list) if venue != PerpVenue::Hyperliquid && list.is_empty() => {
            return Verdict::Broken("no long/short numbers for BTC or ETH".into());
        }
        Ok(list) => list
            .iter()
            .map(|l| format!("{} {:.1}% long", l.base, l.long_pct))
            .collect::<Vec<_>>()
            .join(", "),
        Err(err) => return classify(&err),
    };
    Verdict::Ok(format!(
        "{} perpetuals; BTC funding {:+.4}% per 8h, open interest ${:.2}B, mark {:.1}{}",
        stats.len(),
        btc.funding.map(|f| f.per_8h_pct()).unwrap_or_default(),
        btc.open_interest_usd.unwrap_or_default() / 1e9,
        btc.mark.unwrap_or_default(),
        if ls.is_empty() { String::new() } else { format!("; {ls}") }
    ))
}

fn insane(btc: &PerpStat) -> Option<String> {
    let f = btc.funding?;
    if f.rate.abs() > 0.01 || !(1.0..=8.0).contains(&f.interval_hours) {
        return Some(format!("odd BTC funding: {f:?}"));
    }
    if btc.mark.is_some_and(|m| !(1_000.0..10_000_000.0).contains(&m)) {
        return Some(format!("odd BTC mark: {:?}", btc.mark));
    }
    if btc.open_interest_usd.is_some_and(|oi| oi < 1e6) {
        return Some(format!("odd BTC open interest: {:?}", btc.open_interest_usd));
    }
    None
}

fn classify(err: &FeedError) -> Verdict {
    if let FeedError::Http(e) = err {
        let refused = e.status().is_some_and(|s| matches!(s.as_u16(), 403 | 451));
        if e.is_connect() || e.is_timeout() || refused {
            return Verdict::Blocked(ErrorChain(err).to_string());
        }
    }
    Verdict::Broken(ErrorChain(err).to_string())
}
