use screeners_core::{Candle, Interval};
use serde_json::json;

use super::wire::KlineEvent;
use crate::hub::StreamProtocol;

/// `<symbol>@kline_<interval>` streams on the raw `/ws` endpoint.
pub(super) struct BinanceKlines {
    pub ws_url: String,
}

impl StreamProtocol for BinanceKlines {
    fn url(&self) -> String {
        format!("{}/ws", self.ws_url)
    }

    fn stream_name(&self, native: &str, interval: Interval) -> String {
        format!("{}@kline_{}", native.to_ascii_lowercase(), interval.as_str())
    }

    fn control(&self, subscribe: bool, names: &[String], id: u64) -> Vec<String> {
        let method = if subscribe { "SUBSCRIBE" } else { "UNSUBSCRIBE" };
        vec![json!({ "method": method, "params": names, "id": id }).to_string()]
    }

    fn parse(&self, text: &str) -> Vec<(String, Candle, bool)> {
        // Subscription acks ({"result":null,"id":1}) do not parse; skip them.
        let Ok(ev) = serde_json::from_str::<KlineEvent>(text) else { return Vec::new() };
        let Ok(candle) = ev.k.to_candle() else { return Vec::new() };
        vec![(format!("{}@kline_{}", ev.s.to_ascii_lowercase(), ev.k.i), candle, ev.k.x)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_controls_and_parsing() {
        let p = BinanceKlines { ws_url: "wss://x".into() };
        assert_eq!(p.url(), "wss://x/ws");
        assert_eq!(p.stream_name("ETHUSDT", Interval::H1), "ethusdt@kline_1h");
        let msgs = p.control(true, &["ethusdt@kline_1h".into()], 7);
        assert_eq!(msgs, vec![r#"{"id":7,"method":"SUBSCRIBE","params":["ethusdt@kline_1h"]}"#]);
        let raw = include_str!("../../tests/fixtures/binance_kline.json");
        let parsed = p.parse(raw);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "ethusdt@kline_1h");
        assert!(!parsed[0].2);
        assert!(p.parse(r#"{"result":null,"id":1}"#).is_empty());
    }
}
