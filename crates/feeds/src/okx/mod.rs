//! OKX spot adapter.
//!
//! Tickers: REST `/api/v5/market/tickers?instType=SPOT`, polled every 2 s
//! (limit: 20 requests per 2 s per IP). Candles: `candle<bar>` channels on
//! the business WebSocket, with history from `/market/candles` (newest 300)
//! and `/market/history-candles` for older pages (100 at a time). Daily and
//! weekly bars use OKX's UTC-aligned variants (`1Dutc`, `1Wutc`); the plain
//! ones are aligned to Hong Kong time.

mod wire;

use std::sync::Arc;
use std::time::Duration;

use screeners_core::{Candle, Exchange, Interval, Pair, Ticker, decimals_from_tick};
use serde_json::json;

use self::wire::{Envelope, Instrument, OkxTicker, WsPush, row_to_candle};
use crate::hub::StreamProtocol;
use crate::spot::SpotApi;
use crate::{FeedError, VenueConfig, http_client};

const RECENT_LIMIT: u16 = 300;
const HISTORY_LIMIT: u16 = 100;

pub struct Okx {
    rest_url: String,
    ws_url: String,
    http: reqwest::Client,
}

impl Okx {
    pub fn new(cfg: VenueConfig) -> Result<Self, FeedError> {
        Ok(Self { rest_url: cfg.rest_url, ws_url: cfg.ws_url, http: http_client()? })
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Vec<T>, FeedError> {
        let env: Envelope<T> = self
            .http
            .get(format!("{}{path}", self.rest_url))
            .query(query)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        env.into_data()
    }
}

fn bar(interval: Interval) -> &'static str {
    match interval {
        Interval::M1 => "1m",
        Interval::M5 => "5m",
        Interval::M15 => "15m",
        Interval::M30 => "30m",
        Interval::H1 => "1H",
        Interval::H4 => "4H",
        Interval::D1 => "1Dutc",
        Interval::W1 => "1Wutc",
    }
}

impl SpotApi for Okx {
    fn exchange(&self) -> Exchange {
        Exchange::Okx
    }

    async fn pairs(&self, quotes: &[String]) -> Result<Vec<Pair>, FeedError> {
        let rows: Vec<Instrument> =
            self.get("/api/v5/public/instruments", &[("instType", "SPOT".into())]).await?;
        Ok(rows
            .into_iter()
            .filter(|i| i.state == "live")
            .filter(|i| quotes.is_empty() || quotes.contains(&i.quote_ccy))
            .map(|i| Pair {
                exchange: Exchange::Okx,
                price_decimals: decimals_from_tick(&i.tick_sz),
                base: i.base_ccy,
                quote: i.quote_ccy,
                native: i.inst_id,
            })
            .collect())
    }

    async fn tickers(&self) -> Result<Vec<(String, Ticker)>, FeedError> {
        let rows: Vec<OkxTicker> =
            self.get("/api/v5/market/tickers", &[("instType", "SPOT".into())]).await?;
        Ok(rows.into_iter().filter_map(|r| r.to_ticker().ok().map(|t| (r.inst_id, t))).collect())
    }

    async fn candles(
        &self,
        native: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> Result<Vec<Candle>, FeedError> {
        let mut query = vec![("instId", native.to_string()), ("bar", bar(interval).to_string())];
        let path = match end_ms {
            None => {
                query.push(("limit", limit.min(RECENT_LIMIT).to_string()));
                "/api/v5/market/candles"
            }
            Some(end) => {
                // `after` is exclusive: records earlier than this timestamp.
                query.push(("limit", limit.min(HISTORY_LIMIT).to_string()));
                query.push(("after", (end + 1).to_string()));
                "/api/v5/market/history-candles"
            }
        };
        let rows: Vec<Vec<String>> = self.get(path, &query).await?;
        // Newest first on the wire.
        let mut candles: Vec<Candle> = rows.iter().filter_map(|r| row_to_candle(r).ok()).collect();
        candles.reverse();
        Ok(candles)
    }

    fn kline_protocol(&self) -> Arc<dyn StreamProtocol> {
        Arc::new(OkxKlines { ws_url: self.ws_url.clone() })
    }

    /// Candles allow 40 calls per 2 seconds and older history 20: 5 a second is half of the lower one.
    fn rest_gap(&self) -> std::time::Duration {
        std::time::Duration::from_millis(200)
    }
}

/// `candle<bar>` channels on the business endpoint.
struct OkxKlines {
    ws_url: String,
}

impl StreamProtocol for OkxKlines {
    fn url(&self) -> String {
        format!("{}/ws/v5/business", self.ws_url)
    }

    fn stream_name(&self, native: &str, interval: Interval) -> String {
        format!("candle{}:{native}", bar(interval))
    }

    fn control(&self, subscribe: bool, names: &[String], id: u64) -> Vec<String> {
        let args: Vec<_> = names
            .iter()
            .filter_map(|n| n.split_once(':'))
            .map(|(channel, inst)| json!({ "channel": channel, "instId": inst }))
            .collect();
        let op = if subscribe { "subscribe" } else { "unsubscribe" };
        vec![json!({ "id": id.to_string(), "op": op, "args": args }).to_string()]
    }

    fn batch(&self) -> usize {
        20
    }

    fn parse(&self, text: &str) -> Vec<(String, Candle, bool)> {
        // "pong" and subscription events are not candle pushes.
        let Ok(push) = serde_json::from_str::<WsPush>(text) else { return Vec::new() };
        let name = format!("{}:{}", push.arg.channel, push.arg.inst_id);
        push.data
            .iter()
            .filter_map(|row| {
                let candle = row_to_candle(row).ok()?;
                let closed = row.get(8).is_some_and(|c| c == "1");
                Some((name.clone(), candle, closed))
            })
            .collect()
    }

    fn keepalive(&self) -> Option<(Duration, String)> {
        // OKX drops connections that are silent for 30 s.
        Some((Duration::from_secs(25), "ping".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_instruments_tickers_and_candles() {
        let env: Envelope<Instrument> =
            serde_json::from_str(include_str!("../../tests/fixtures/okx_instruments.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let rows = env.into_data().unwrap_or_default();
        assert_eq!(rows[0].inst_id, "BTC-USDT");
        assert_eq!(rows[0].quote_ccy, "USDT");
        assert_eq!(decimals_from_tick(&rows[1].tick_sz), Some(2));

        let env: Envelope<OkxTicker> =
            serde_json::from_str(include_str!("../../tests/fixtures/okx_tickers.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let t =
            env.into_data().unwrap_or_default()[0].to_ticker().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((t.last, t.open_24h, t.quote_volume_24h), (97000.0, 95000.0, 1_234_567_890.5));

        let env: Envelope<Vec<String>> =
            serde_json::from_str(include_str!("../../tests/fixtures/okx_candles.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let rows = env.into_data().unwrap_or_default();
        let c = row_to_candle(&rows[0]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c.open_time, c.close, c.volume), (1_766_480_400_000, 97010.5, 12.5));
    }

    #[test]
    fn error_codes_become_errors() {
        let env: Envelope<OkxTicker> =
            serde_json::from_str(r#"{"code":"50011","msg":"Too Many Requests","data":[]}"#)
                .unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(env.into_data(), Err(FeedError::Api(_))));
    }

    #[test]
    fn stream_protocol() {
        let p = OkxKlines { ws_url: "wss://ws.okx.com:8443".into() };
        assert_eq!(p.url(), "wss://ws.okx.com:8443/ws/v5/business");
        assert_eq!(p.stream_name("BTC-USDT", Interval::D1), "candle1Dutc:BTC-USDT");
        let msg = &p.control(true, &["candle1H:BTC-USDT".into()], 3)[0];
        assert_eq!(
            msg,
            r#"{"args":[{"channel":"candle1H","instId":"BTC-USDT"}],"id":"3","op":"subscribe"}"#
        );
        let parsed = p.parse(include_str!("../../tests/fixtures/okx_ws_candle.json"));
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "candle1H:BTC-USDT");
        assert!(parsed[0].2, "confirm 1 means closed");
        assert!(p.parse("pong").is_empty());
        assert!(
            p.parse(r#"{"event":"subscribe","arg":{"channel":"candle1H","instId":"BTC-USDT"}}"#)
                .is_empty()
        );
    }
}
