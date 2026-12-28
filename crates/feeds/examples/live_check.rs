//! Checks exchange adapters against the real exchanges.
//!
//! ```sh
//! cargo run -p screeners-feeds --example live_check -- binance okx bybit kraken coinbase
//! ```
//!
//! For each exchange it runs the real feed for a short while (pairs,
//! tickers, history, live candles), then pages back in history and opens a
//! chart stream. Exit code 1 means an adapter reached an exchange but could
//! not read its data, which is a bug. Network blocks and regional
//! restrictions are reported but do not fail the run: CI machines sit in
//! regions that some exchanges refuse.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::time::Duration;

use screeners_core::{Exchange, Interval, MarketEvent, Pair};
use screeners_feeds::hub::{HubEvent, KlineHub};
use screeners_feeds::spot::SpotConfig;
use screeners_feeds::{ErrorChain, FeedError, Venue, VenueConfig};
use tokio::sync::mpsc;
use tokio::time::timeout;

const FEED_SECONDS: u64 = 25;

#[derive(Debug)]
enum Verdict {
    Ok,
    Blocked(String),
    Broken(String),
}

#[tokio::main]
async fn main() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let names: Vec<String> = std::env::args().skip(1).collect();
    let names = if names.is_empty() { vec!["binance".into()] } else { names };

    let mut report = String::from("| Exchange | Result | Details |\n|---|---|---|\n");
    let mut broken = false;
    for name in names {
        let Ok(exchange) = name.parse::<Exchange>() else {
            eprintln!("unknown exchange {name}");
            std::process::exit(2);
        };
        let (verdict, details) = check(exchange).await;
        let label = match &verdict {
            Verdict::Ok => "ok".to_string(),
            Verdict::Blocked(why) => format!("not reachable ({why})"),
            Verdict::Broken(why) => {
                broken = true;
                format!("BROKEN: {why}")
            }
        };
        println!("{exchange}: {label}\n{details}");
        let _ = writeln!(report, "| {exchange} | {label} | {} |", details.replace('\n', "<br>"));
    }
    println!("\n{report}");
    if let Ok(path) = std::env::var("GITHUB_STEP_SUMMARY") {
        let _ = std::fs::write(path, format!("## Live exchange check\n\n{report}"));
    }
    if broken {
        std::process::exit(1);
    }
}

fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

/// Network-level failures and regional refusals are not adapter bugs.
fn classify(err: &FeedError) -> Verdict {
    let text = ErrorChain(err).to_string();
    match err {
        FeedError::Http(e) if e.is_connect() || e.is_timeout() => Verdict::Blocked(text),
        FeedError::Http(e) if e.status().is_some_and(|s| [403, 451].contains(&s.as_u16())) => {
            Verdict::Blocked(text)
        }
        FeedError::Ws(_) => Verdict::Blocked(text),
        _ => Verdict::Broken(text),
    }
}

async fn check(exchange: Exchange) -> (Verdict, String) {
    let Some(cfg) = VenueConfig::default_for(exchange) else {
        return (Verdict::Blocked("no adapter".into()), String::new());
    };
    let venue = match Venue::new(exchange, cfg) {
        Ok(v) => v,
        Err(err) => return (Verdict::Broken(ErrorChain(&err).to_string()), String::new()),
    };
    let mut details = String::new();

    // 1. Pairs, as a reachability probe with a clear error.
    let quotes = SpotConfig::default().quotes;
    let pairs = match timeout(Duration::from_secs(30), venue.pairs(&quotes)).await {
        Ok(Ok(p)) if !p.is_empty() => p,
        Ok(Ok(_)) => return (Verdict::Broken("no pairs listed".into()), details),
        Ok(Err(err)) => return (classify(&err), details),
        Err(_) => return (Verdict::Blocked("timed out listing pairs".into()), details),
    };
    let _ = writeln!(details, "pairs: {}", pairs.len());

    // 2. The whole feed for a short while.
    let (tx, mut rx) = mpsc::channel(100_000);
    let spot = SpotConfig { top_n: 3, backfill: 60, ..SpotConfig::default() };
    let feed = tokio::spawn(venue.clone().run(spot, tx));
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut volumes: HashMap<String, f64> = HashMap::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(FEED_SECONDS);
    while let Ok(Some(event)) = tokio::time::timeout_at(deadline, rx.recv()).await {
        let kind = match event {
            MarketEvent::Listing(_) => "listing",
            MarketEvent::Ticker { pair_id, ticker } => {
                volumes.insert(pair_id, ticker.quote_volume_24h);
                "ticker"
            }
            MarketEvent::Candle { closed: true, .. } => "closed candle",
            MarketEvent::Candle { .. } => "live candle",
            MarketEvent::Backfill { .. } => "backfill",
            MarketEvent::Status { connected: true, .. } => "connected",
            MarketEvent::Status { .. } => "disconnected",
            MarketEvent::Coins(_)
            | MarketEvent::Global(_)
            | MarketEvent::FearGreed(_)
            | MarketEvent::Futures(_) => "other",
        };
        *counts.entry(kind).or_default() += 1;
    }
    feed.abort();
    let _ = writeln!(details, "feed events in {FEED_SECONDS}s: {counts:?}");
    for needed in ["listing", "ticker", "backfill", "live candle"] {
        if !counts.contains_key(needed) {
            return (Verdict::Broken(format!("feed sent no {needed} events")), details);
        }
    }

    // 3. History paging and a chart stream on the busiest BTC pair, so a
    // quiet market does not look like a broken stream.
    let volume = |p: &&Pair| volumes.get(&p.id()).copied().unwrap_or(0.0);
    let btc = pairs
        .iter()
        .filter(|p| p.base == "BTC")
        .max_by(|a, b| volume(a).total_cmp(&volume(b)))
        .or_else(|| pairs.first())
        .cloned();
    let Some(pair) = btc else { return (Verdict::Ok, details) };
    match venue.candles(&pair.native, Interval::H1, 100, None).await {
        Ok(recent) if !recent.is_empty() => {
            let first = recent[0].open_time;
            let older = venue.candles(&pair.native, Interval::H1, 50, Some(first - 1)).await;
            let _ = writeln!(
                details,
                "{} 1h: {} recent, {} older",
                pair.native,
                recent.len(),
                older.map(|o| o.len().to_string()).unwrap_or_else(|e| ErrorChain(&e).to_string())
            );
        }
        Ok(_) => return (Verdict::Broken(format!("no 1h candles for {}", pair.native)), details),
        Err(err) => return (classify(&err), details),
    }
    let hub = KlineHub::spawn(venue.kline_protocol(), 4);
    match hub.watch(&pair.native, Interval::M1).await {
        Some(mut watch) => {
            // Like the chart service: the newest REST page seeds exchanges
            // whose live bars are built from trades.
            let asked_at = unix_ms();
            if let Ok(recent) = venue.candles(&pair.native, Interval::M1, 5, None).await
                && let Some(last) = recent.last()
            {
                hub.seed(&pair.native, Interval::M1, *last, asked_at);
            }
            // Up to 30 s for the first candle, then a few more seconds to see
            // whether updates keep coming.
            let mut seen: Vec<f64> = Vec::new();
            let mut wait = Duration::from_secs(30);
            while seen.len() < 5 {
                match timeout(wait, watch.events.recv()).await {
                    Ok(Ok(HubEvent::Candle { candle, .. })) => seen.push(candle.close),
                    Ok(Ok(HubEvent::Reconnected)) => continue,
                    _ => break,
                }
                wait = Duration::from_secs(10);
            }
            match seen.last() {
                Some(close) => {
                    let _ = writeln!(
                        details,
                        "chart stream: {} live 1m updates, last close {close}",
                        seen.len()
                    );
                }
                None => {
                    return (
                        Verdict::Broken("chart stream sent no candle in 30 s".into()),
                        details,
                    );
                }
            }
        }
        None => return (Verdict::Broken("hub refused the watch".into()), details),
    }
    (Verdict::Ok, details)
}
