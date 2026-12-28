use screeners_core::{Candle, Interval, Pair, Ticker};

use super::pair_from_info;
use super::wire::{ExchangeInfo, RestKline, RestMiniTicker, rest_kline_to_candle};
use crate::FeedError;

pub(super) async fn spot_pairs(
    http: &reqwest::Client,
    base: &str,
    quotes: &[String],
) -> Result<Vec<Pair>, FeedError> {
    // The full list is about 18 MB and can take longer than the client's
    // usual timeout. Trading symbols without permission sets are about
    // 2.6 MB, which is all we read anyway.
    let info: ExchangeInfo = http
        .get(format!("{base}/api/v3/exchangeInfo"))
        .query(&[
            ("permissions", "SPOT"),
            ("symbolStatus", "TRADING"),
            ("showPermissionSets", "false"),
        ])
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(info
        .symbols
        .into_iter()
        .filter(|s| s.status == "TRADING" && s.is_spot_trading_allowed)
        .filter(|s| quotes.is_empty() || quotes.contains(&s.quote_asset))
        .map(|s| pair_from_info(&s.symbol, &s.base_asset, &s.quote_asset, s.price_decimals()))
        .collect())
}

/// 24h mini tickers for every symbol, as `(native symbol, ticker)`.
/// Rows that fail to parse are skipped and logged.
pub(super) async fn mini_tickers(
    http: &reqwest::Client,
    base: &str,
) -> Result<Vec<(String, Ticker)>, FeedError> {
    let rows: Vec<RestMiniTicker> = http
        .get(format!("{base}/api/v3/ticker/24hr"))
        .query(&[("type", "MINI")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| match r.to_ticker() {
            Ok(t) => Some((r.symbol, t)),
            Err(err) => {
                tracing::debug!(symbol = %r.symbol, %err, "binance: skipping ticker");
                None
            }
        })
        .collect())
}

/// Candles oldest first, ending at `end_ms` (inclusive) or now.
pub(super) async fn klines(
    http: &reqwest::Client,
    base: &str,
    symbol: &str,
    interval: Interval,
    limit: u16,
    end_ms: Option<i64>,
) -> Result<Vec<Candle>, FeedError> {
    let mut req = http
        .get(format!("{base}/api/v3/klines"))
        .query(&[("symbol", symbol), ("interval", interval.as_str())])
        .query(&[("limit", limit)]);
    if let Some(end) = end_ms {
        req = req.query(&[("endTime", end)]);
    }
    let rows: Vec<RestKline> = req.send().await?.error_for_status()?.json().await?;
    rows.iter().map(rest_kline_to_candle).collect()
}
