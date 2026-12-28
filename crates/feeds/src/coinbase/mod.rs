//! Coinbase Exchange spot adapter (public REST plus the WebSocket feed).
//!
//! Pairs: REST `/products`. Tickers: the feed's `ticker` channel. Coinbase
//! has no REST call that returns every product's 24h numbers, so the
//! startup snapshot also comes from that channel, which sends each product's
//! latest ticker right after subscribing. Coinbase reports base volume only;
//! quote volume is base volume times the last price.
//!
//! Candles: the public feed has no candle channel, so live bars are built
//! from the `matches` channel (every trade), see [`trades`]. History comes
//! from REST `/products/{id}/candles`, up to 300 per request, in 1m, 5m,
//! 15m, 1h, 6h and 1d sizes only; 30m, 4h and 1w bars are merged from 15m,
//! 1h and 1d ones. Public REST allows 10 requests per second per IP; this
//! adapter spaces its calls to stay at half that.

mod trades;
mod wire;

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use screeners_core::{Candle, Exchange, Interval, MarketEvent, Pair, Ticker, decimals_from_tick};
use serde_json::json;
use tokio::sync::{Mutex, mpsc};
use tokio::time::Instant;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use self::trades::CoinbaseTrades;
use self::wire::{Product, WsMessage, candle_row, format_ms};
use crate::hub::StreamProtocol;
use crate::spot::SpotApi;
use crate::{Backoff, ErrorChain, FeedError, VenueConfig, http_client, now_ms};

/// Most candles one REST request returns.
pub const PAGE: u16 = 300;
/// Gap between REST calls: half of the public limit of 10 per second.
const REST_SPACING: Duration = Duration::from_millis(200);
const TICKER_BATCH: usize = 100;
/// How long the startup snapshot waits for tickers to come in.
const SNAPSHOT_WAIT: Duration = Duration::from_secs(8);
const HEALTHY_AFTER: Duration = Duration::from_secs(60);

pub struct Coinbase {
    rest_url: String,
    ws_url: String,
    http: reqwest::Client,
    /// Product ids from the last `pairs` call, for the ticker snapshot.
    products: RwLock<Vec<String>>,
    /// When the next REST call may go out.
    next_call: Mutex<Instant>,
}

impl Coinbase {
    pub fn new(cfg: VenueConfig) -> Result<Self, FeedError> {
        Ok(Self {
            rest_url: cfg.rest_url,
            ws_url: cfg.ws_url,
            http: http_client()?,
            products: RwLock::default(),
            next_call: Mutex::new(Instant::now()),
        })
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, FeedError> {
        self.pace().await;
        Ok(self
            .http
            .get(format!("{}{path}", self.rest_url))
            .query(query)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    /// Takes the next free REST slot and waits for it.
    async fn pace(&self) {
        let at = {
            let mut next = self.next_call.lock().await;
            let at = (*next).max(Instant::now());
            *next = at + REST_SPACING;
            at
        };
        tokio::time::sleep_until(at).await;
    }
}

/// The REST candle size used for `interval` (seconds), and how many of them
/// make one bar.
fn granularity(interval: Interval) -> (i64, i64) {
    match interval {
        Interval::M1 => (60, 1),
        Interval::M5 => (300, 1),
        Interval::M15 => (900, 1),
        Interval::M30 => (900, 2),
        Interval::H1 => (3600, 1),
        Interval::H4 => (3600, 4),
        Interval::D1 => (86_400, 1),
        Interval::W1 => (86_400, 7),
    }
}

/// REST requests covering `[from, until)` in steps of `step` ms, as
/// inclusive (start, end) pairs of at most `PAGE` candles. Pages overlap by
/// one candle, so it does not matter whether the exchange treats `end` as
/// inclusive.
fn pages(from: i64, until: i64, step: i64) -> Vec<(i64, i64)> {
    let span = (i64::from(PAGE) - 1) * step;
    let mut out = Vec::new();
    let mut start = from;
    while start < until {
        let end = (start + span).min(until - step).max(start);
        out.push((start, end));
        if end + step >= until {
            break;
        }
        start = end;
    }
    out
}

/// Sorts REST candles, drops duplicates and merges them into `interval` bars.
fn merge_into(interval: Interval, mut rows: Vec<Candle>) -> Vec<Candle> {
    rows.sort_by_key(|c| c.open_time);
    rows.dedup_by_key(|c| c.open_time);
    let mut out: Vec<Candle> = Vec::new();
    for c in rows {
        let open_time = interval.bucket_start(c.open_time);
        match out.last_mut() {
            Some(bar) if bar.open_time == open_time => {
                bar.high = bar.high.max(c.high);
                bar.low = bar.low.min(c.low);
                bar.close = c.close;
                bar.volume += c.volume;
            }
            _ => out.push(Candle { open_time, ..c }),
        }
    }
    out
}

impl SpotApi for Coinbase {
    fn exchange(&self) -> Exchange {
        Exchange::Coinbase
    }

    async fn pairs(&self, quotes: &[String]) -> Result<Vec<Pair>, FeedError> {
        let rows: Vec<Product> = self.get("/products", &[]).await?;
        let pairs: Vec<Pair> = rows
            .into_iter()
            .filter(Product::tradable)
            .filter(|p| quotes.is_empty() || quotes.contains(&p.quote_currency))
            .map(|p| Pair {
                exchange: Exchange::Coinbase,
                price_decimals: decimals_from_tick(&p.quote_increment),
                base: p.base_currency,
                quote: p.quote_currency,
                native: p.id,
            })
            .collect();
        *self.products.write().unwrap_or_else(PoisonError::into_inner) =
            pairs.iter().map(|p| p.native.clone()).collect();
        Ok(pairs)
    }

    /// The startup snapshot: subscribe to every product's ticker, collect
    /// what arrives for a few seconds, then close. The ticker stream takes
    /// over from there.
    async fn tickers(&self) -> Result<Vec<(String, Ticker)>, FeedError> {
        let products = self.products.read().unwrap_or_else(PoisonError::into_inner).clone();
        if products.is_empty() {
            return Ok(Vec::new());
        }
        let (mut ws, _) = connect_async(self.ws_url.as_str()).await?;
        for msg in subscribe_tickers(&products) {
            ws.send(Message::Text(msg.into())).await?;
        }
        let mut found: HashMap<String, Ticker> = HashMap::new();
        let deadline = Instant::now() + SNAPSHOT_WAIT;
        while found.len() < products.len() {
            let Ok(Some(msg)) = tokio::time::timeout_at(deadline, ws.next()).await else { break };
            let Message::Text(text) = msg? else { continue };
            match serde_json::from_str::<WsMessage>(&text) {
                Ok(WsMessage::Ticker(t)) => {
                    if let Some(ticker) = t.to_ticker(now_ms()) {
                        found.insert(t.product_id, ticker);
                    }
                }
                Ok(WsMessage::Error { message, reason }) => {
                    return Err(FeedError::Api(format!("coinbase: {message}: {reason}")));
                }
                _ => {}
            }
        }
        let _ = ws.close(None).await;
        if found.is_empty() {
            return Err(FeedError::Api("coinbase: no tickers arrived".into()));
        }
        Ok(found.into_iter().collect())
    }

    async fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> Result<Vec<Candle>, FeedError> {
        let (seconds, _) = granularity(interval);
        let step = seconds * 1000;
        let now = now_ms();
        let last_open = interval.bucket_start(end_ms.unwrap_or(now).min(now));
        let first_open = last_open - (i64::from(limit.max(1)) - 1) * interval.millis();
        let until = (last_open + interval.millis()).min(now + step);
        let mut rows = Vec::new();
        for (start, end) in pages(first_open, until, step) {
            let query = [
                ("granularity", seconds.to_string()),
                ("start", format_ms(start)?),
                ("end", format_ms(end)?),
            ];
            let page: Vec<[f64; 6]> =
                self.get(&format!("/products/{native}/candles"), &query).await?;
            rows.extend(page.iter().map(candle_row));
        }
        let mut bars = merge_into(interval, rows);
        bars.retain(|c| c.open_time >= first_open && c.open_time <= last_open);
        Ok(bars)
    }

    fn kline_protocol(&self) -> Arc<dyn StreamProtocol> {
        Arc::new(CoinbaseTrades::new(self.ws_url.clone()))
    }

    /// 10 public calls a second: 5 is half.
    fn rest_gap(&self) -> std::time::Duration {
        std::time::Duration::from_millis(200)
    }

    async fn stream_tickers(
        self: Arc<Self>,
        ids: Arc<HashMap<String, String>>,
        events: mpsc::Sender<MarketEvent>,
    ) {
        let products: Vec<String> = ids.keys().cloned().collect();
        let mut backoff = Backoff::default();
        loop {
            let started = Instant::now();
            let result = run_tickers(&self.ws_url, &products, &ids, &events).await;
            if events.send(status(false)).await.is_err() || matches!(result, Err(FeedError::Closed))
            {
                return;
            }
            if let Err(err) = result {
                tracing::warn!(err = %ErrorChain(&err), "coinbase: ticker stream dropped");
            }
            if started.elapsed() > HEALTHY_AFTER {
                backoff.reset();
            }
            backoff.wait().await;
        }
    }
}

fn subscribe_tickers(products: &[String]) -> Vec<String> {
    products
        .chunks(TICKER_BATCH)
        .map(|chunk| {
            json!({ "type": "subscribe", "product_ids": chunk, "channels": ["ticker"] }).to_string()
        })
        .collect()
}

async fn run_tickers(
    url: &str,
    products: &[String],
    ids: &HashMap<String, String>,
    events: &mpsc::Sender<MarketEvent>,
) -> Result<(), FeedError> {
    let (mut ws, _) = connect_async(url).await?;
    for msg in subscribe_tickers(products) {
        ws.send(Message::Text(msg.into())).await?;
    }
    events.send(status(true)).await?;
    tracing::info!(products = products.len(), "coinbase: ticker stream connected");
    while let Some(msg) = ws.next().await {
        let Message::Text(text) = msg? else { continue };
        match serde_json::from_str::<WsMessage>(&text) {
            Ok(WsMessage::Ticker(t)) => {
                let Some(pair_id) = ids.get(&t.product_id) else { continue };
                let Some(ticker) = t.to_ticker(now_ms()) else { continue };
                events.send(MarketEvent::Ticker { pair_id: pair_id.clone(), ticker }).await?;
            }
            Ok(WsMessage::Error { message, reason }) => {
                return Err(FeedError::Api(format!("coinbase: {message}: {reason}")));
            }
            _ => {}
        }
    }
    Ok(())
}

fn status(connected: bool) -> MarketEvent {
    MarketEvent::Status { exchange: Exchange::Coinbase, connected }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600_000;

    fn bar(open_time: i64, open: f64, high: f64, low: f64, close: f64, volume: f64) -> Candle {
        Candle { open_time, open, high, low, close, volume, taker_buy_volume: None }
    }

    #[test]
    fn parses_products_and_keeps_tradable_ones() {
        let rows: Vec<Product> =
            serde_json::from_str(include_str!("../../tests/fixtures/coinbase_products.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let ids: Vec<&str> = rows.iter().filter(|p| p.tradable()).map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["BTC-USD", "ETH-USDT", "BTC-EUR"]);
        assert_eq!(decimals_from_tick(&rows[0].quote_increment), Some(2));
    }

    #[test]
    fn parses_rest_candles() {
        let rows: Vec<[f64; 6]> =
            serde_json::from_str(include_str!("../../tests/fixtures/coinbase_candles.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let c = candle_row(&rows[0]);
        // Coinbase orders each row as time, low, high, open, close, volume.
        assert_eq!(c, bar(1_798_027_200_000, 97000.0, 97150.0, 96900.5, 97100.25, 120.5));
        let merged = merge_into(Interval::H1, rows.iter().map(candle_row).collect());
        assert_eq!(merged.len(), 3);
        assert!(merged[0].open_time < merged[2].open_time, "oldest first");
    }

    #[test]
    fn merges_small_bars_into_larger_ones() {
        // 2026-12-23 08:00 to 13:00 UTC: one 4h bar from 08:00, then 12:00.
        let t = 1_798_012_800_000;
        let hours: Vec<Candle> = (0..5)
            .map(|i| bar(t + i * HOUR, 10.0 + i as f64, 20.0 + i as f64, 5.0, 11.0 + i as f64, 1.0))
            .collect();
        let bars = merge_into(Interval::H4, hours);
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0], bar(t, 10.0, 23.0, 5.0, 14.0, 4.0));
        assert_eq!(bars[1], bar(t + 4 * HOUR, 14.0, 24.0, 5.0, 15.0, 1.0));
        // Days merge into Monday-based weeks.
        let monday = 1_797_811_200_000; // 2026-12-21
        let days: Vec<Candle> =
            (-1..7).map(|i| bar(monday + i * 24 * HOUR, 1.0, 2.0, 0.5, 1.5, 1.0)).collect();
        let weeks = merge_into(Interval::W1, days);
        assert_eq!(weeks.iter().map(|w| w.volume).collect::<Vec<_>>(), [1.0, 7.0]);
        assert_eq!(weeks[1].open_time, monday);
    }

    #[test]
    fn pages_stay_under_the_request_cap() {
        let step = 60_000;
        // 1,000 minutes: four requests of at most 300 candles, overlapping by one.
        let p = pages(0, 1000 * step, step);
        assert_eq!(p.len(), 4);
        assert!(p.iter().all(|(s, e)| (e - s) / step < i64::from(PAGE)));
        assert_eq!(p[0], (0, 299 * step));
        assert_eq!(p[1].0, 299 * step);
        assert_eq!(p.last().map(|x| x.1), Some(999 * step));
        // A short range is one request.
        assert_eq!(pages(0, 5 * step, step), vec![(0, 4 * step)]);
    }

    #[test]
    fn tickers_use_base_volume_times_price() {
        let msg: WsMessage =
            serde_json::from_str(include_str!("../../tests/fixtures/coinbase_ws_ticker.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let WsMessage::Ticker(t) = msg else { panic!("expected a ticker") };
        let ticker = t.to_ticker(1).unwrap_or_else(|| panic!("ticker"));
        assert_eq!((ticker.last, ticker.open_24h, ticker.high_24h), (97012.34, 95500.0, 97600.0));
        assert!((ticker.quote_volume_24h - 8123.45678901 * 97012.34).abs() < 1e-3);
        assert!(ticker.event_time > 1_798_000_000_000, "uses the message time");
        assert_eq!(subscribe_tickers(&["BTC-USD".into()]).len(), 1);
    }

    #[test]
    fn granularities_divide_each_timeframe() {
        for iv in [
            Interval::M1,
            Interval::M5,
            Interval::M15,
            Interval::M30,
            Interval::H1,
            Interval::H4,
            Interval::D1,
            Interval::W1,
        ] {
            let (seconds, per_bar) = granularity(iv);
            assert_eq!(seconds * 1000 * per_bar, iv.millis(), "{iv:?}");
        }
    }
}
