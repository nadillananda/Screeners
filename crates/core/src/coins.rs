//! One row per coin: pairs that share a base asset, merged.

use std::collections::HashMap;

use crate::screen::Row;
use crate::summary::is_usd_quote;

/// Merges the pairs of each base asset into one row. The row is the busiest
/// dollar pair's, with:
///
/// - `quote_volume_24h`: the 24h volume of all the coin's dollar pairs added
///   up, so filters and sorting see the whole coin;
/// - `markets`: how many pairs it stands for, on any quote;
/// - `price_gap_pct`: the gap between the highest and lowest price among
///   its dollar pairs, percent of the lowest (`None` with only one).
///
/// Pairs priced in something other than dollars count as markets but not
/// toward volume or the gap, since their numbers are not in dollars. Rows
/// come out in the order their coin first appears.
pub fn by_coin(rows: &[Row]) -> Vec<Row> {
    let mut groups: HashMap<&str, Vec<&Row>> = HashMap::new();
    let mut order: Vec<&str> = Vec::new();
    for row in rows {
        let group = groups.entry(row.base.as_str()).or_default();
        if group.is_empty() {
            order.push(row.base.as_str());
        }
        group.push(row);
    }
    order.into_iter().filter_map(|base| groups.get(base).map(|g| merge(g))).collect()
}

fn merge(group: &[&Row]) -> Row {
    let dollar: Vec<&Row> = group.iter().copied().filter(|r| is_usd_quote(&r.quote)).collect();
    let pool = if dollar.is_empty() { group } else { &dollar[..] };
    let busiest = pool
        .iter()
        .copied()
        .max_by(|a, b| a.quote_volume_24h.total_cmp(&b.quote_volume_24h).then(b.id.cmp(&a.id)))
        .unwrap_or(group[0]);
    let mut row = busiest.clone();
    row.markets = Some(u16::try_from(group.len()).unwrap_or(u16::MAX));
    if !dollar.is_empty() {
        row.quote_volume_24h = dollar.iter().map(|r| r.quote_volume_24h).sum();
        let live: Vec<f64> = dollar.iter().filter(|r| !r.stale).map(|r| r.price).collect();
        let (lo, hi) =
            live.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
        row.price_gap_pct = (live.len() > 1 && lo > 0.0).then_some((hi - lo) / lo * 100.0);
    }
    row.updated_at = group.iter().map(|r| r.updated_at).max().unwrap_or(row.updated_at);
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::Exchange;

    fn row(base: &str, quote: &str, price: f64, volume: f64) -> Row {
        Row {
            id: format!("binance:{base}-{quote}"),
            exchange: Exchange::Binance,
            base: base.into(),
            quote: quote.into(),
            price,
            price_decimals: None,
            change_24h_pct: 0.0,
            quote_volume_24h: volume,
            rsi14: None,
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
            stale: false,
            updated_at: 1,
        }
    }

    #[test]
    fn pairs_of_one_coin_become_one_row() {
        let rows = vec![
            row("TAO", "USDT", 184.0, 20_000_000.0),
            row("BTC", "USDT", 50_000.0, 700_000_000.0),
            row("TAO", "USDC", 184.5, 2_000_000.0),
        ];
        let coins = by_coin(&rows);
        assert_eq!(coins.len(), 2);
        let tao = &coins[0];
        assert_eq!(tao.id, "binance:TAO-USDT", "the busiest pair stands for the coin");
        assert_eq!(tao.markets, Some(2));
        assert_eq!(tao.quote_volume_24h, 22_000_000.0);
        let gap = tao.price_gap_pct.unwrap_or_default();
        assert!((gap - 0.5 / 184.0 * 100.0).abs() < 1e-9, "{gap}");
        assert_eq!((coins[1].markets, coins[1].price_gap_pct), (Some(1), None));
    }

    #[test]
    fn other_quotes_count_as_markets_only() {
        let mut btc_quoted = row("ETH", "BTC", 0.03, 900.0);
        btc_quoted.updated_at = 9;
        let rows = vec![row("ETH", "USDT", 1500.0, 1_000_000.0), btc_quoted];
        let eth = &by_coin(&rows)[0];
        assert_eq!(
            (eth.markets, eth.quote_volume_24h, eth.price_gap_pct),
            (Some(2), 1_000_000.0, None)
        );
        assert_eq!(eth.updated_at, 9, "the newest change in the group");
    }

    #[test]
    fn stale_pairs_stay_out_of_the_gap() {
        let mut old = row("SOL", "USDC", 10.0, 5.0);
        old.stale = true;
        let rows = vec![row("SOL", "USDT", 60.0, 10.0), old];
        assert_eq!(by_coin(&rows)[0].price_gap_pct, None);
    }
}
