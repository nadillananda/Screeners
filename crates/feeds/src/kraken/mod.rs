//! Kraken spot adapter (REST plus WebSocket v2).
//!
//! Pairs: REST `AssetPairs`; Kraken's legacy asset codes are renamed to the
//! common ones (`XBT` to `BTC`, `XDG` to `DOGE`). Tickers: the v2 `ticker`
//! channel, because the REST ticker's "open" is today's open (since 00:00
//! UTC), not the price 24 hours ago. Candles: the v2 `ohlc` channel, which
//! never flags a bar as final (the shared runner closes a bar when the next
//! one starts), with history from REST `OHLC`. Kraken only serves the latest
//! 720 bars over REST, so older chart history comes from our own storage.

mod wire;

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use screeners_core::{Candle, Exchange, Interval, MarketEvent, Pair, Ticker};
use serde_json::json;
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use self::wire::{AssetPair, Envelope, RestTicker, WsMessage, ohlc_rows, ws_ohlc_candle};
use crate::hub::StreamProtocol;
use crate::spot::SpotApi;
use crate::{Backoff, ErrorChain, FeedError, VenueConfig, http_client, now_ms};

const TICKER_BATCH: usize = 100;
const HEALTHY_AFTER: Duration = Duration::from_secs(60);
const PING_EVERY: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Names {
    /// v2 symbol (`BTC/USD`) to the REST name (`XBTUSD`).
    rest_by_symbol: HashMap<String, String>,
    /// REST result key (`XXBTZUSD`) to the v2 symbol.
    symbol_by_key: HashMap<String, String>,
}

pub struct Kraken {
    rest_url: String,
    ws_url: String,
    http: reqwest::Client,
    names: RwLock<Names>,
}

impl Kraken {
    pub fn new(cfg: VenueConfig) -> Result<Self, FeedError> {
        Ok(Self {
            rest_url: cfg.rest_url,
            ws_url: cfg.ws_url,
            http: http_client()?,
            names: RwLock::default(),
        })
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, FeedError> {
        let env: Envelope<T> = self
            .http
            .get(format!("{}{path}", self.rest_url))
            .query(query)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        env.into_result()
    }

    fn rest_name(&self, symbol: &str) -> String {
        let names = self.names.read().unwrap_or_else(PoisonError::into_inner);
        names.rest_by_symbol.get(symbol).cloned().unwrap_or_else(|| symbol.replace('/', ""))
    }
}

/// Kraken's legacy codes for a few assets.
pub(crate) fn normalize(asset: &str) -> String {
    match asset {
        "XBT" => "BTC".into(),
        "XDG" => "DOGE".into(),
        other => other.into(),
    }
}

fn minutes(interval: Interval) -> u32 {
    match interval {
        Interval::M1 => 1,
        Interval::M5 => 5,
        Interval::M15 => 15,
        Interval::M30 => 30,
        Interval::H1 => 60,
        Interval::H4 => 240,
        Interval::D1 => 1440,
        Interval::W1 => 10080,
    }
}

impl SpotApi for Kraken {
    fn exchange(&self) -> Exchange {
        Exchange::Kraken
    }

    async fn pairs(&self, quotes: &[String]) -> Result<Vec<Pair>, FeedError> {
        let rows: HashMap<String, AssetPair> = self.get("/0/public/AssetPairs", &[]).await?;
        let mut names = Names::default();
        let mut out = Vec::new();
        for (key, p) in rows {
            if p.status.as_deref().is_some_and(|s| s != "online") {
                continue;
            }
            let Some((base, quote)) = p.wsname.as_deref().and_then(|w| w.split_once('/')) else {
                continue;
            };
            let (base, quote) = (normalize(base), normalize(quote));
            let symbol = format!("{base}/{quote}");
            names.rest_by_symbol.insert(symbol.clone(), p.altname.clone());
            names.symbol_by_key.insert(key, symbol.clone());
            if quotes.is_empty() || quotes.contains(&quote) {
                out.push(Pair {
                    exchange: Exchange::Kraken,
                    base,
                    quote,
                    native: symbol,
                    price_decimals: p.pair_decimals,
                });
            }
        }
        *self.names.write().unwrap_or_else(PoisonError::into_inner) = names;
        Ok(out)
    }

    /// REST snapshot, used at startup for ranking. Its open is today's open;
    /// the ticker stream replaces these values within a second.
    async fn tickers(&self) -> Result<Vec<(String, Ticker)>, FeedError> {
        let rows: HashMap<String, RestTicker> = self.get("/0/public/Ticker", &[]).await?;
        let names = self.names.read().unwrap_or_else(PoisonError::into_inner);
        let now = now_ms();
        Ok(rows
            .into_iter()
            .filter_map(|(key, t)| {
                let symbol = names.symbol_by_key.get(&key)?;
                Some((symbol.clone(), t.to_ticker(now).ok()?))
            })
            .collect())
    }

    async fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> Result<Vec<Candle>, FeedError> {
        let query = [("pair", self.rest_name(native)), ("interval", minutes(interval).to_string())];
        let result: HashMap<String, serde_json::Value> = self.get("/0/public/OHLC", &query).await?;
        let rows =
            result.into_iter().find(|(k, _)| k != "last").map(|(_, v)| v).unwrap_or_default();
        let mut candles = ohlc_rows(&rows)?;
        if let Some(end) = end_ms {
            candles.retain(|c| c.open_time <= end);
        }
        let skip = candles.len().saturating_sub(usize::from(limit));
        Ok(candles.split_off(skip))
    }

    fn kline_protocol(&self) -> Arc<dyn StreamProtocol> {
        Arc::new(KrakenOhlc { ws_url: self.ws_url.clone() })
    }

    /// Public calls drain a small counter about once a second.
    fn rest_gap(&self) -> std::time::Duration {
        std::time::Duration::from_millis(1000)
    }

    async fn stream_tickers(
        self: Arc<Self>,
        ids: Arc<HashMap<String, String>>,
        events: mpsc::Sender<MarketEvent>,
    ) {
        let url = format!("{}/v2", self.ws_url);
        let symbols: Vec<String> = ids.keys().cloned().collect();
        let mut backoff = Backoff::default();
        loop {
            let started = tokio::time::Instant::now();
            let result = run_tickers(&url, &symbols, &ids, &events).await;
            if events.send(status(false)).await.is_err() || matches!(result, Err(FeedError::Closed))
            {
                return;
            }
            if let Err(err) = result {
                tracing::warn!(err = %ErrorChain(&err), "kraken: ticker stream dropped");
            }
            if started.elapsed() > HEALTHY_AFTER {
                backoff.reset();
            }
            backoff.wait().await;
        }
    }
}

async fn run_tickers(
    url: &str,
    symbols: &[String],
    ids: &HashMap<String, String>,
    events: &mpsc::Sender<MarketEvent>,
) -> Result<(), FeedError> {
    let (mut ws, _) = connect_async(url).await?;
    for (i, chunk) in symbols.chunks(TICKER_BATCH).enumerate() {
        let msg = json!({ "method": "subscribe", "params": { "channel": "ticker", "symbol": chunk }, "req_id": i + 1 });
        ws.send(Message::Text(msg.to_string().into())).await?;
    }
    events.send(status(true)).await?;
    tracing::info!(symbols = symbols.len(), "kraken: ticker stream connected");
    let mut ping = tokio::time::interval(PING_EVERY);
    ping.reset();
    loop {
        tokio::select! {
            msg = ws.next() => {
                let Some(msg) = msg else { return Ok(()) };
                let Message::Text(text) = msg? else { continue };
                let Ok(WsMessage::Ticker { data }) = serde_json::from_str::<WsMessage>(&text) else { continue };
                for t in data {
                    let Some(pair_id) = ids.get(&t.symbol) else { continue };
                    events.send(MarketEvent::Ticker { pair_id: pair_id.clone(), ticker: t.to_ticker(now_ms()) }).await?;
                }
            }
            _ = ping.tick() => {
                ws.send(Message::Text(r#"{"method":"ping"}"#.into())).await?;
            }
        }
    }
}

fn status(connected: bool) -> MarketEvent {
    MarketEvent::Status { exchange: Exchange::Kraken, connected }
}

/// The v2 `ohlc` channel. One subscription message per timeframe.
struct KrakenOhlc {
    ws_url: String,
}

impl StreamProtocol for KrakenOhlc {
    fn url(&self) -> String {
        format!("{}/v2", self.ws_url)
    }

    fn stream_name(&self, native: &str, interval: Interval) -> String {
        format!("{native}@{}", minutes(interval))
    }

    fn control(&self, subscribe: bool, names: &[String], id: u64) -> Vec<String> {
        let mut by_interval: HashMap<u32, Vec<&str>> = HashMap::new();
        for name in names {
            if let Some((symbol, mins)) = name.rsplit_once('@')
                && let Ok(mins) = mins.parse()
            {
                by_interval.entry(mins).or_default().push(symbol);
            }
        }
        let method = if subscribe { "subscribe" } else { "unsubscribe" };
        let mut groups: Vec<_> = by_interval.into_iter().collect();
        groups.sort_by_key(|(mins, _)| *mins);
        groups
            .into_iter()
            .map(|(mins, symbols)| {
                json!({ "method": method, "params": { "channel": "ohlc", "symbol": symbols, "interval": mins }, "req_id": id })
                    .to_string()
            })
            .collect()
    }

    fn parse(&self, text: &str) -> Vec<(String, Candle, bool)> {
        let Ok(WsMessage::Ohlc { data }) = serde_json::from_str::<WsMessage>(text) else {
            return Vec::new();
        };
        data.iter()
            .filter_map(|bar| {
                Some((format!("{}@{}", bar.symbol, bar.interval), ws_ohlc_candle(bar).ok()?, false))
            })
            .collect()
    }

    fn keepalive(&self) -> Option<(Duration, String)> {
        Some((PING_EVERY, r#"{"method":"ping"}"#.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_legacy_assets() {
        assert_eq!(normalize("XBT"), "BTC");
        assert_eq!(normalize("XDG"), "DOGE");
        assert_eq!(normalize("ETH"), "ETH");
    }

    #[test]
    fn parses_rest_payloads() {
        let env: Envelope<HashMap<String, AssetPair>> =
            serde_json::from_str(include_str!("../../tests/fixtures/kraken_asset_pairs.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let pairs = env.into_result().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(pairs["XXBTZUSD"].wsname.as_deref(), Some("XBT/USD"));
        assert_eq!(pairs["XXBTZUSD"].altname, "XBTUSD");
        assert_eq!(pairs["XETHZUSD"].pair_decimals, Some(2));

        let env: Envelope<HashMap<String, RestTicker>> =
            serde_json::from_str(include_str!("../../tests/fixtures/kraken_ticker.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let t = env.into_result().unwrap_or_else(|e| panic!("{e}"))["XXBTZUSD"]
            .to_ticker(5)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((t.last, t.high_24h, t.base_volume_24h), (97000.0, 97600.0, 2000.0));
        assert_eq!(t.quote_volume_24h, 2000.0 * 96000.0);

        let env: Envelope<HashMap<String, serde_json::Value>> =
            serde_json::from_str(include_str!("../../tests/fixtures/kraken_ohlc.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let result = env.into_result().unwrap_or_else(|e| panic!("{e}"));
        let candles = ohlc_rows(&result["XXBTZUSD"]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(candles.len(), 2);
        assert_eq!((candles[0].open_time, candles[1].close), (1_766_476_800_000, 97010.5));
    }

    #[test]
    fn error_lists_become_errors() {
        let env: Envelope<HashMap<String, RestTicker>> =
            serde_json::from_str(r#"{"error":["EQuery:Unknown asset pair"]}"#)
                .unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(env.into_result(), Err(FeedError::Api(_))));
    }

    #[test]
    fn ws_tickers_use_the_rolling_change() {
        let msg: WsMessage =
            serde_json::from_str(include_str!("../../tests/fixtures/kraken_ws_ticker.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let WsMessage::Ticker { data } = msg else { panic!("expected ticker") };
        let t = data[0].to_ticker(1);
        assert_eq!(t.open_24h, 97000.0 - 1500.0);
        assert!((t.change_pct() - 1500.0 / 95500.0 * 100.0).abs() < 1e-9);
    }

    #[test]
    fn stream_protocol() {
        let p = KrakenOhlc { ws_url: "wss://ws.kraken.com".into() };
        assert_eq!(p.url(), "wss://ws.kraken.com/v2");
        assert_eq!(p.stream_name("BTC/USD", Interval::H1), "BTC/USD@60");
        let msgs =
            p.control(true, &["BTC/USD@60".into(), "ETH/USD@60".into(), "BTC/USD@1".into()], 4);
        assert_eq!(msgs.len(), 2, "one message per timeframe");
        assert!(msgs[0].contains(r#""interval":1"#));
        assert!(msgs[1].contains(r#""symbol":["BTC/USD","ETH/USD"]"#));
        let parsed = p.parse(include_str!("../../tests/fixtures/kraken_ws_ohlc.json"));
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "BTC/USD@60");
        assert_eq!(parsed[0].1.open_time, 1_766_480_400_000);
        assert!(p.parse(r#"{"channel":"heartbeat"}"#).is_empty());
    }
}
