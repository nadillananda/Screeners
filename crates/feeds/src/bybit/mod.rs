//! Bybit spot adapter (API v5).
//!
//! Tickers: REST `/v5/market/tickers?category=spot`, polled every 2 s.
//! Candles: `kline.<interval>.<symbol>` topics on the public spot WebSocket,
//! with history from `/v5/market/kline` (up to 1,000 bars per request).
//! Spot subscriptions carry at most 10 topics per request, and the
//! connection wants a ping every 20 s.

mod wire;

use std::sync::Arc;
use std::time::Duration;

use screeners_core::{Candle, Exchange, Interval, Pair, Ticker, decimals_from_tick};
use serde_json::json;

use self::wire::{BybitTicker, Envelope, Instrument, Kline, ListResult, WsKline, row_to_candle};
use crate::hub::StreamProtocol;
use crate::spot::SpotApi;
use crate::{FeedError, VenueConfig, http_client};

pub struct Bybit {
    rest_url: String,
    ws_url: String,
    http: reqwest::Client,
}

impl Bybit {
    pub fn new(cfg: VenueConfig) -> Result<Self, FeedError> {
        Ok(Self { rest_url: cfg.rest_url, ws_url: cfg.ws_url, http: http_client()? })
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<ListResult<T>, FeedError> {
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
}

fn code(interval: Interval) -> &'static str {
    match interval {
        Interval::M1 => "1",
        Interval::M5 => "5",
        Interval::M15 => "15",
        Interval::M30 => "30",
        Interval::H1 => "60",
        Interval::H4 => "240",
        Interval::D1 => "D",
        Interval::W1 => "W",
    }
}

impl SpotApi for Bybit {
    fn exchange(&self) -> Exchange {
        Exchange::Bybit
    }

    async fn pairs(&self, quotes: &[String]) -> Result<Vec<Pair>, FeedError> {
        let mut out = Vec::new();
        let mut cursor = String::new();
        // Paged; spot usually fits in one page of 1,000.
        for _ in 0..10 {
            let mut query = vec![("category", "spot".to_string()), ("limit", "1000".to_string())];
            if !cursor.is_empty() {
                query.push(("cursor", cursor.clone()));
            }
            let page: ListResult<Instrument> =
                self.get("/v5/market/instruments-info", &query).await?;
            out.extend(
                page.list
                    .into_iter()
                    .filter(|i| i.status == "Trading")
                    .filter(|i| quotes.is_empty() || quotes.contains(&i.quote_coin))
                    .map(|i| Pair {
                        exchange: Exchange::Bybit,
                        price_decimals: i
                            .price_filter
                            .as_ref()
                            .and_then(|f| decimals_from_tick(&f.tick_size)),
                        base: i.base_coin,
                        quote: i.quote_coin,
                        native: i.symbol,
                    }),
            );
            cursor = page.next_page_cursor.unwrap_or_default();
            if cursor.is_empty() {
                break;
            }
        }
        Ok(out)
    }

    async fn tickers(&self) -> Result<Vec<(String, Ticker)>, FeedError> {
        let page: ListResult<BybitTicker> =
            self.get("/v5/market/tickers", &[("category", "spot".into())]).await?;
        let time = page.time;
        Ok(page
            .list
            .into_iter()
            .filter_map(|r| r.to_ticker(time).ok().map(|t| (r.symbol, t)))
            .collect())
    }

    async fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> Result<Vec<Candle>, FeedError> {
        let mut query = vec![
            ("category", "spot".to_string()),
            ("symbol", native.to_string()),
            ("interval", code(interval).to_string()),
            ("limit", limit.min(1000).to_string()),
        ];
        if let Some(end) = end_ms {
            query.push(("end", end.to_string()));
        }
        let page: ListResult<Kline> = self.get("/v5/market/kline", &query).await?;
        // Newest first on the wire.
        let mut candles: Vec<Candle> =
            page.list.iter().filter_map(|r| row_to_candle(r).ok()).collect();
        candles.reverse();
        Ok(candles)
    }

    fn kline_protocol(&self) -> Arc<dyn StreamProtocol> {
        Arc::new(BybitKlines { ws_url: self.ws_url.clone() })
    }

    /// About 600 calls per 5 seconds per IP: 20 a second is well under half.
    fn rest_gap(&self) -> std::time::Duration {
        std::time::Duration::from_millis(50)
    }
}

/// `kline.<interval>.<symbol>` topics on the public spot endpoint.
struct BybitKlines {
    ws_url: String,
}

impl StreamProtocol for BybitKlines {
    fn url(&self) -> String {
        format!("{}/v5/public/spot", self.ws_url)
    }

    fn stream_name(&self, native: &str, interval: Interval) -> String {
        format!("kline.{}.{native}", code(interval))
    }

    fn control(&self, subscribe: bool, names: &[String], id: u64) -> Vec<String> {
        let op = if subscribe { "subscribe" } else { "unsubscribe" };
        vec![json!({ "req_id": id.to_string(), "op": op, "args": names }).to_string()]
    }

    fn batch(&self) -> usize {
        10
    }

    fn parse(&self, text: &str) -> Vec<(String, Candle, bool)> {
        // Pongs and subscription replies are not kline pushes.
        let Ok(push) = serde_json::from_str::<WsKline>(text) else { return Vec::new() };
        push.data
            .iter()
            .filter_map(|k| Some((push.topic.clone(), k.to_candle().ok()?, k.confirm)))
            .collect()
    }

    fn keepalive(&self) -> Option<(Duration, String)> {
        Some((Duration::from_secs(20), r#"{"op":"ping"}"#.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture<T: serde::de::DeserializeOwned>(raw: &str) -> ListResult<T> {
        let env: Envelope<T> = serde_json::from_str(raw).unwrap_or_else(|e| panic!("{e}"));
        env.into_result().unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn parses_rest_payloads() {
        let pairs: ListResult<Instrument> =
            fixture(include_str!("../../tests/fixtures/bybit_instruments.json"));
        assert_eq!(pairs.list[0].symbol, "BTCUSDT");
        let tick = pairs.list[0].price_filter.as_ref().map(|f| f.tick_size.as_str());
        assert_eq!(tick.and_then(decimals_from_tick), Some(2));
        assert_eq!(pairs.next_page_cursor.as_deref(), Some(""));

        let tickers: ListResult<BybitTicker> =
            fixture(include_str!("../../tests/fixtures/bybit_tickers.json"));
        let t = tickers.list[0].to_ticker(tickers.time).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((t.last, t.open_24h, t.quote_volume_24h), (97000.0, 96000.0, 450_000_000.0));
        assert_eq!(t.event_time, 1_766_480_460_000);

        let klines: ListResult<Kline> =
            fixture(include_str!("../../tests/fixtures/bybit_kline.json"));
        let c = row_to_candle(&klines.list[0]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c.open_time, c.close), (1_766_480_400_000, 97010.5));
    }

    #[test]
    fn error_codes_become_errors() {
        let env: Envelope<BybitTicker> = serde_json::from_str(
            r#"{"retCode":10006,"retMsg":"Too many visits!","result":{},"time":1}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(env.into_result(), Err(FeedError::Api(_))));
    }

    #[test]
    fn stream_protocol() {
        let p = BybitKlines { ws_url: "wss://stream.bybit.com".into() };
        assert_eq!(p.url(), "wss://stream.bybit.com/v5/public/spot");
        assert_eq!(p.stream_name("BTCUSDT", Interval::H4), "kline.240.BTCUSDT");
        assert_eq!(
            p.control(false, &["kline.60.BTCUSDT".into()], 9)[0],
            r#"{"args":["kline.60.BTCUSDT"],"op":"unsubscribe","req_id":"9"}"#
        );
        let parsed = p.parse(include_str!("../../tests/fixtures/bybit_ws_kline.json"));
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "kline.60.BTCUSDT");
        assert_eq!(parsed[0].1.close, 97010.5);
        assert!(!parsed[0].2);
        assert!(p.parse(r#"{"success":true,"ret_msg":"pong","op":"ping"}"#).is_empty());
    }
}
