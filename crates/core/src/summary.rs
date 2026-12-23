//! Market-wide numbers for the summary strip above the table.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::screen::Row;

/// Quote assets treated as US dollars when adding up volume.
const USD_QUOTES: [&str; 5] = ["USDT", "USDC", "FDUSD", "TUSD", "DAI"];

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
    out.leaders = LEADERS
        .iter()
        .filter_map(|base| {
            // Prefer USDT, then USDC, for the same coin.
            ["USDT", "USDC"].iter().find_map(|quote| {
                rows.iter().find(|r| !r.stale && r.base == *base && r.quote == *quote)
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
    use crate::market::Exchange;

    fn row(base: &str, quote: &str, change: f64, rsi: Option<f64>, stale: bool) -> Row {
        Row {
            id: format!("binance:{base}-{quote}"),
            exchange: Exchange::Binance,
            base: base.into(),
            quote: quote.into(),
            price: 10.0,
            change_24h_pct: change,
            quote_volume_24h: 100.0,
            rsi14: rsi,
            ema20_dist_pct: None,
            ema50_dist_pct: None,
            atr14_pct: None,
            rel_volume: None,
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
    }

    #[test]
    fn empty_input_is_all_zero() {
        assert_eq!(summarize(&[]), MarketSummary::default());
    }
}
