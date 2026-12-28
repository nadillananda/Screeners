//! Market cap, rank and supply for the top coins, and global numbers, from
//! CoinGecko's free API. Five calls every 10 minutes: four pages of 250
//! coins and `/global`. Works without a key; a free demo key raises the
//! limit and goes in the `x-cg-demo-api-key` header.

use std::collections::HashMap;
use std::time::Duration;

use screeners_core::{CoinInfo, GlobalNumbers, MarketEvent};
use serde::Deserialize;
use tokio::sync::mpsc;

use super::{OnRefresh, backoff, check_rate, wait_after};
use crate::{ErrorChain, FeedError, http_client};

#[derive(Debug, Clone)]
pub struct CoinGeckoConfig {
    pub base_url: String,
    pub api_key: Option<String>,
    /// How often to refresh.
    pub every: Duration,
    /// Pages of 250 coins, biggest first.
    pub pages: u32,
}

impl Default for CoinGeckoConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.coingecko.com/api/v3".into(),
            api_key: None,
            every: Duration::from_secs(600),
            pages: 4,
        }
    }
}

/// Pause between the calls of one refresh, to be gentle with the keyless
/// limit that everyone on the same IP shares.
const BETWEEN_CALLS: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
struct Market {
    symbol: String,
    name: String,
    market_cap: Option<f64>,
    market_cap_rank: Option<u32>,
    circulating_supply: Option<f64>,
    total_supply: Option<f64>,
    max_supply: Option<f64>,
}

#[derive(Deserialize)]
struct Global {
    data: GlobalData,
}

#[derive(Deserialize)]
struct GlobalData {
    total_market_cap: HashMap<String, f64>,
    market_cap_change_percentage_24h_usd: f64,
    market_cap_percentage: HashMap<String, f64>,
}

/// Refreshes until the engine goes away. `on_refresh` sees each good batch
/// of numbers, to keep them across restarts.
pub async fn run(
    cfg: CoinGeckoConfig,
    events: mpsc::Sender<MarketEvent>,
    on_refresh: Option<OnRefresh>,
) {
    let http = match http_client() {
        Ok(http) => http,
        Err(err) => {
            tracing::error!(err = %ErrorChain(&err), "coingecko: no http client");
            return;
        }
    };
    let mut backoff = backoff();
    loop {
        match refresh(&http, &cfg, &events, on_refresh.as_ref()).await {
            Ok(coins) => {
                tracing::info!(coins, "coingecko numbers refreshed");
                backoff.reset();
                tokio::time::sleep(cfg.every).await;
            }
            Err(FeedError::Closed) => return,
            Err(err) => {
                tracing::warn!(err = %ErrorChain(&err), "coingecko refresh failed, keeping the last numbers");
                wait_after(&err, &mut backoff).await;
            }
        }
    }
}

async fn refresh(
    http: &reqwest::Client,
    cfg: &CoinGeckoConfig,
    events: &mpsc::Sender<MarketEvent>,
    on_refresh: Option<&OnRefresh>,
) -> Result<usize, FeedError> {
    let send = async |event: MarketEvent| {
        if let Some(keep) = on_refresh {
            keep(&event);
        }
        events.send(event).await.map_err(|_| FeedError::Closed)
    };
    let mut markets = Vec::new();
    for page in 1..=cfg.pages {
        let rows: Vec<Market> = get(
            http,
            cfg,
            "/coins/markets",
            &[
                ("vs_currency", "usd".to_string()),
                ("order", "market_cap_desc".to_string()),
                ("per_page", "250".to_string()),
                ("page", page.to_string()),
            ],
        )
        .await?;
        markets.extend(rows);
        tokio::time::sleep(BETWEEN_CALLS).await;
    }
    let coins = biggest_by_symbol(markets);
    let count = coins.len();
    send(MarketEvent::Coins(coins)).await?;
    let global: Global = get(http, cfg, "/global", &[]).await?;
    if let Some(numbers) = global_numbers(&global.data) {
        send(MarketEvent::Global(numbers)).await?;
    }
    Ok(count)
}

async fn get<T: serde::de::DeserializeOwned>(
    http: &reqwest::Client,
    cfg: &CoinGeckoConfig,
    path: &str,
    query: &[(&str, String)],
) -> Result<T, FeedError> {
    let mut req = http.get(format!("{}{path}", cfg.base_url)).query(query);
    if let Some(key) = &cfg.api_key {
        req = req.header("x-cg-demo-api-key", key);
    }
    Ok(check_rate(req.send().await?)?.json().await?)
}

/// One coin per upper-case symbol: when several share a symbol, the biggest
/// market cap wins. Coins without a market cap or rank are left out.
fn biggest_by_symbol(markets: Vec<Market>) -> Vec<CoinInfo> {
    let mut best: HashMap<String, CoinInfo> = HashMap::new();
    for m in markets {
        let (Some(market_cap), Some(rank)) = (m.market_cap, m.market_cap_rank) else { continue };
        if market_cap <= 0.0 {
            continue;
        }
        let symbol = m.symbol.to_ascii_uppercase();
        if best.get(&symbol).is_some_and(|b| b.market_cap >= market_cap) {
            continue;
        }
        best.insert(
            symbol.clone(),
            CoinInfo {
                symbol,
                name: m.name,
                market_cap,
                rank,
                circulating_supply: m.circulating_supply,
                total_supply: m.total_supply,
                max_supply: m.max_supply,
            },
        );
    }
    let mut out: Vec<CoinInfo> = best.into_values().collect();
    out.sort_by_key(|c| c.rank);
    out
}

fn global_numbers(data: &GlobalData) -> Option<GlobalNumbers> {
    Some(GlobalNumbers {
        total_market_cap: *data.total_market_cap.get("usd")?,
        market_cap_change_24h_pct: data.market_cap_change_percentage_24h_usd,
        btc_dominance: data.market_cap_percentage.get("btc").copied().unwrap_or_default(),
        eth_dominance: data.market_cap_percentage.get("eth").copied().unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_markets_and_keeps_the_biggest_coin_per_symbol() {
        let markets: Vec<Market> =
            serde_json::from_str(include_str!("../../tests/fixtures/coingecko_markets.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let coins = biggest_by_symbol(markets);
        let btc = coins.iter().find(|c| c.symbol == "BTC").unwrap_or_else(|| panic!("BTC"));
        assert_eq!((btc.rank, btc.market_cap), (1, 992_683_554_252.0));
        assert_eq!(btc.max_supply, Some(21_000_000.0));
        // Two coins use the symbol "U": the bigger one wins.
        let u = coins.iter().find(|c| c.symbol == "U").unwrap_or_else(|| panic!("U"));
        assert_eq!(u.name, "Big U Example");
        assert!(coins.iter().all(|c| c.symbol != "NOCAP"), "no market cap, left out");
        assert!(coins.windows(2).all(|w| w[0].rank <= w[1].rank), "sorted by rank");
    }

    #[test]
    fn parses_global_numbers() {
        let g: Global =
            serde_json::from_str(include_str!("../../tests/fixtures/coingecko_global.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let n = global_numbers(&g.data).unwrap_or_else(|| panic!("numbers"));
        assert_eq!(n.total_market_cap, 3_105_000_000_000.0);
        assert!((n.btc_dominance - 56.21).abs() < 1e-9);
        assert!((n.market_cap_change_24h_pct + 1.32).abs() < 1e-9);
    }
}
