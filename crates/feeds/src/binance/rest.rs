use futures_util::{StreamExt, stream};
use screeners_core::{Candle, Interval, MarketEvent, Pair, Ticker};
use tokio::sync::mpsc;

use super::pair_from_info;
use super::wire::{ExchangeInfo, RestKline, RestMiniTicker, rest_kline_to_candle};
use crate::{ErrorChain, FeedError};

/// Parallel kline requests during backfill.
const BACKFILL_CONCURRENCY: usize = 8;

pub(super) async fn spot_pairs(
    http: &reqwest::Client,
    base: &str,
    quotes: &[String],
) -> Result<Vec<Pair>, FeedError> {
    let info: ExchangeInfo = http
        .get(format!("{base}/api/v3/exchangeInfo"))
        .query(&[("permissions", "SPOT")])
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
        .map(|s| pair_from_info(&s.symbol, &s.base_asset, &s.quote_asset))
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

/// Raw kline rows, oldest first, ending at `end_ms` (inclusive) or now.
async fn fetch_klines(
    http: &reqwest::Client,
    base: &str,
    symbol: &str,
    interval: Interval,
    limit: u16,
    end_ms: Option<i64>,
) -> Result<Vec<RestKline>, FeedError> {
    let mut req = http
        .get(format!("{base}/api/v3/klines"))
        .query(&[("symbol", symbol), ("interval", interval.as_str())])
        .query(&[("limit", limit)]);
    if let Some(end) = end_ms {
        req = req.query(&[("endTime", end)]);
    }
    Ok(req.send().await?.error_for_status()?.json().await?)
}

/// Read-only REST client for chart history. Cheap to clone.
#[derive(Clone)]
pub struct BinanceRest {
    http: reqwest::Client,
    base: String,
}

impl BinanceRest {
    pub fn new(base: impl Into<String>) -> Result<Self, FeedError> {
        Ok(Self { http: super::http_client()?, base: base.into() })
    }

    /// Up to `limit` candles, oldest first, ending at `end_ms` (inclusive)
    /// or now. When no end is given, the last candle is usually still open.
    pub async fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> Result<Vec<Candle>, FeedError> {
        fetch_klines(&self.http, &self.base, native, interval, limit, end_ms)
            .await?
            .iter()
            .map(rest_kline_to_candle)
            .collect()
    }
}

/// Closed candles, oldest first, plus the bar still in progress if there is one.
async fn recent_klines(
    http: &reqwest::Client,
    base: &str,
    symbol: &str,
    interval: Interval,
    limit: u16,
    now_ms: i64,
) -> Result<(Vec<Candle>, Option<Candle>), FeedError> {
    let rows = fetch_klines(http, base, symbol, interval, limit, None).await?;
    // The last row is usually the bar still in progress (close time ahead of now).
    let mut closed = Vec::with_capacity(rows.len());
    let mut open = None;
    for row in &rows {
        let candle = rest_kline_to_candle(row)?;
        if row.6 < now_ms {
            closed.push(candle);
        } else {
            open = Some(candle);
        }
    }
    Ok((closed, open))
}

/// Loads history for `symbols` and emits one `Backfill` event per pair, then
/// the open bar so live values (like relative volume) show up right away.
/// A failed symbol is logged and skipped; it fills in on the next reconnect.
pub(super) async fn backfill(
    http: &reqwest::Client,
    base: &str,
    symbols: &[(String, String)],
    interval: Interval,
    limit: u16,
    now_ms: i64,
    events: &mpsc::Sender<MarketEvent>,
) -> Result<(), FeedError> {
    // Owned items keep the stream's future `Send` without higher-ranked
    // lifetime trouble in `buffer_unordered`.
    let mut results = stream::iter(symbols.iter().cloned())
        .map(|(native, pair_id)| async move {
            let result = recent_klines(http, base, &native, interval, limit, now_ms).await;
            (pair_id, result)
        })
        .buffer_unordered(BACKFILL_CONCURRENCY);

    while let Some((pair_id, result)) = results.next().await {
        match result {
            Ok((candles, open)) => {
                events.send(MarketEvent::Backfill { pair_id: pair_id.clone(), candles }).await?;
                if let Some(candle) = open {
                    events.send(MarketEvent::Candle { pair_id, candle, closed: false }).await?;
                }
            }
            Err(err) => {
                tracing::warn!(%pair_id, err = %ErrorChain(&err), "binance: backfill failed")
            }
        }
    }
    Ok(())
}
