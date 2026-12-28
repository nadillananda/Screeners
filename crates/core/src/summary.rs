//! Market-wide numbers for the summary strip above the table.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::market::{Exchange, FearGreed, GlobalNumbers};
use crate::screen::Row;

/// Quote assets treated as US dollars when adding up volume.
const USD_QUOTES: [&str; 6] = ["USD", "USDT", "USDC", "FDUSD", "TUSD", "DAI"];

/// True for quote assets counted as US dollars.
pub fn is_usd_quote(quote: &str) -> bool {
    USD_QUOTES.contains(&quote)
}

/// When a leader coin trades on several exchanges, the first listed wins.
const EXCHANGE_ORDER: [Exchange; 5] =
    [Exchange::Binance, Exchange::Coinbase, Exchange::Kraken, Exchange::Okx, Exchange::Bybit];

/// Coins shown as quick links in the strip, in this order.
const LEADERS: [&str; 3] = ["BTC", "ETH", "SOL"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MarketSummary {
    pub pairs: u32,
    pub gainers: u32,
    pub losers: u32,
    /// Sum of 24h quote volume over USD-stablecoin pairs.
    pub usd_volume_24h: f64,
    /// Mean RSI 14 over pairs that have one. A rough mood gauge, 0 to 100.
    pub avg_rsi: Option<f64>,
    pub leaders: Vec<Quote>,
    /// Exchanges with at least one live row, in a fixed order.
    pub exchanges: Vec<Exchange>,
    /// Total market cap and dominance (CoinGecko), when that source is on.
    pub global: Option<GlobalNumbers>,
    /// The Crypto Fear & Greed Index (alternative.me), when that source is on.
    pub fear_greed: Option<FearGreed>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Quote {
    pub id: String,
    pub base: String,
    pub price: f64,
    pub change_24h_pct: f64,
}

/// Builds the summary from every row in a snapshot. Stale rows are left out
/// so a dropped feed does not freeze the numbers.
pub fn summarize(rows: &[Row]) -> MarketSummary {
    let mut out = MarketSummary::default();
    let (mut rsi_sum, mut rsi_n) = (0.0, 0u32);
    for row in rows.iter().filter(|r| !r.stale) {
        out.pairs += 1;
        if row.change_24h_pct > 0.0 {
            out.gainers += 1;
        } else if row.change_24h_pct < 0.0 {
            out.losers += 1;
        }
        if USD_QUOTES.contains(&row.quote.as_str()) {
            out.usd_volume_24h += row.quote_volume_24h;
        }
        if let Some(rsi) = row.rsi14 {
            rsi_sum += rsi;
            rsi_n += 1;
        }
    }
    out.avg_rsi = (rsi_n > 0).then(|| rsi_sum / f64::from(rsi_n));
    out.exchanges = EXCHANGE_ORDER
        .iter()
        .copied()
        .filter(|ex| rows.iter().any(|r| !r.stale && r.exchange == *ex))
        .collect();
    out.leaders = LEADERS
        .iter()
        .filter_map(|base| {
            // Prefer USDT, then USDC, then USD, and exchanges in a fixed order.
            ["USDT", "USDC", "USD"].iter().find_map(|quote| {
                EXCHANGE_ORDER.iter().find_map(|ex| {
                    rows.iter().find(|r| {
                        !r.stale && r.exchange == *ex && r.base == *base && r.quote == *quote
                    })
                })
            })
        })
        .map(|r| Quote {
            id: r.id.clone(),
            base: r.base.clone(),
            price: r.price,
            change_24h_pct: r.change_24h_pct,
        })
        .collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(base: &str, quote: &str, change: f64, rsi: Option<f64>, stale: bool) -> Row {
        Row {
            id: format!("binance:{base}-{quote}"),
            exchange: Exchange::Binance,
            base: base.into(),
            quote: quote.into(),
            price: 10.0,
            price_decimals: None,
            change_24h_pct: change,
            quote_volume_24h: 100.0,
            rsi14: rsi,
            ema20_dist_pct: None,
            ema50_dist_pct: None,
            atr14_pct: None,
            rel_volume: None,
            change_1h_pct: None,
            change_4h_pct: None,
            change_7d_pct: None,
            change_30d_pct: None,
            rsi14_15m: None,
            rsi14_4h: None,
            rsi14_1d: None,
            ema50_1d_dist_pct: None,
            ema200_1d_dist_pct: None,
            buy_share_1h: None,
            buy_share_24h: None,
            market_cap: None,
            market_cap_rank: None,
            markets: None,
            price_gap_pct: None,
            funding_8h_pct: None,
            open_interest_usd: None,
            oi_change_24h_pct: None,
            stale,
            updated_at: 0,
        }
    }

    #[test]
    fn counts_breadth_volume_and_mood() {
        let rows = vec![
            row("BTC", "USDC", 1.0, Some(60.0), false),
            row("BTC", "USDT", 2.0, Some(70.0), false),
            row("ETH", "BTC", -1.0, None, false),
            row("SOL", "USDT", 0.0, Some(50.0), true),
        ];
        let s = summarize(&rows);
        assert_eq!((s.pairs, s.gainers, s.losers), (3, 2, 1));
        assert_eq!(s.usd_volume_24h, 200.0);
        assert_eq!(s.avg_rsi, Some(65.0));
        let leaders: Vec<_> = s.leaders.iter().map(|q| q.id.as_str()).collect();
        assert_eq!(leaders, ["binance:BTC-USDT"], "USDT preferred, stale SOL skipped");
        assert_eq!(s.exchanges, [Exchange::Binance]);
    }

    #[test]
    fn empty_input_is_all_zero() {
        assert_eq!(summarize(&[]), MarketSummary::default());
    }
}
