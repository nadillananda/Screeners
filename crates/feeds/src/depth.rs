//! Live order book and trades for single pairs, shared by every viewer of
//! a pair. Binance only for now: its partial book stream (top 20 levels
//! every 100 ms) and aggregated trades, over one combined connection per
//! pair. The connection closes 30 seconds after its last viewer leaves.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures_util::StreamExt;
use screeners_core::{OrderBook, TradePrint};
use serde::Deserialize;
use tokio::sync::broadcast;
use tokio::time::Instant;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use crate::{Backoff, ErrorChain, now_ms, parse_num};

/// How long a connection stays open with nobody watching.
const LINGER: Duration = Duration::from_secs(30);
const CHECK_EVERY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub enum DepthEvent {
    Book(Arc<OrderBook>),
    Trade(TradePrint),
}

struct Entry {
    tx: broadcast::Sender<DepthEvent>,
    viewers: usize,
    idle_since: Option<Instant>,
}

/// Cheap to clone.
#[derive(Clone)]
pub struct DepthHub {
    ws_url: String,
    entries: Arc<Mutex<HashMap<String, Entry>>>,
}

/// A viewer of one pair. Dropping it lets the connection close.
pub struct DepthWatch {
    pub events: broadcast::Receiver<DepthEvent>,
    _release: Release,
}

struct Release {
    key: String,
    hub: DepthHub,
}

impl Drop for Release {
    fn drop(&mut self) {
        let mut entries = self.hub.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(e) = entries.get_mut(&self.key) {
            e.viewers = e.viewers.saturating_sub(1);
            if e.viewers == 0 {
                e.idle_since = Some(Instant::now());
            }
        }
    }
}

impl DepthHub {
    /// `ws_url` is Binance's stream host, e.g. `wss://data-stream.binance.vision`.
    pub fn binance(ws_url: &str) -> Self {
        Self { ws_url: ws_url.trim_end_matches('/').to_string(), entries: Arc::default() }
    }

    /// Starts watching a pair by its native symbol, e.g. `BTCUSDT`.
    pub fn watch(&self, native: &str) -> DepthWatch {
        let key = native.to_ascii_lowercase();
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = entries.entry(key.clone()).or_insert_with(|| {
            let (tx, _) = broadcast::channel(256);
            tokio::spawn(run(self.clone(), key.clone(), tx.clone()));
            Entry { tx, viewers: 0, idle_since: None }
        });
        entry.viewers += 1;
        entry.idle_since = None;
        DepthWatch { events: entry.tx.subscribe(), _release: Release { key, hub: self.clone() } }
    }

    /// Removes the entry once it has been idle long enough. True means stop.
    fn done(&self, key: &str) -> bool {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let idle =
            entries.get(key).is_none_or(|e| e.idle_since.is_some_and(|t| t.elapsed() >= LINGER));
        if idle {
            entries.remove(key);
        }
        idle
    }
}

/// Keeps one pair's connection up until it has been idle for [`LINGER`].
async fn run(hub: DepthHub, key: String, tx: broadcast::Sender<DepthEvent>) {
    let url = format!("{}/stream?streams={key}@depth20@100ms/{key}@aggTrade", hub.ws_url);
    let mut backoff = Backoff::default();
    let mut check = tokio::time::interval(CHECK_EVERY);
    loop {
        let mut socket = match connect_async(url.as_str()).await {
            Ok((socket, _)) => {
                tracing::info!(pair = %key, "order book stream open");
                backoff.reset();
                socket
            }
            Err(err) => {
                tracing::warn!(pair = %key, err = %ErrorChain(&err), "order book stream connect failed");
                if hub.done(&key) {
                    return;
                }
                backoff.wait().await;
                continue;
            }
        };
        loop {
            tokio::select! {
                msg = socket.next() => match msg {
                    Some(Ok(Message::Text(text))) => {
                        if let Some(event) = parse(&text) {
                            // Nobody listening right now is fine.
                            let _ = tx.send(event);
                        }
                    }
                    Some(Ok(_)) => {}
                    Some(Err(_)) | None => break,
                },
                _ = check.tick() => {
                    if hub.done(&key) {
                        tracing::info!(pair = %key, "order book stream closed: nobody watching");
                        return;
                    }
                }
            }
        }
        if hub.done(&key) {
            return;
        }
        backoff.wait().await;
    }
}

#[derive(Deserialize)]
struct Combined<'a> {
    #[serde(borrow)]
    stream: &'a str,
    data: serde_json::Value,
}

#[derive(Deserialize)]
struct Depth {
    bids: Vec<[String; 2]>,
    asks: Vec<[String; 2]>,
}

#[derive(Deserialize)]
struct AggTrade {
    p: String,
    q: String,
    #[serde(rename = "T")]
    time: i64,
    /// The buyer was the maker, so the seller took the bid.
    m: bool,
}

/// One combined-stream frame as a book or a trade.
fn parse(text: &str) -> Option<DepthEvent> {
    let frame: Combined = serde_json::from_str(text).ok()?;
    if frame.stream.ends_with("@aggTrade") {
        let t: AggTrade = serde_json::from_value(frame.data).ok()?;
        return Some(DepthEvent::Trade(TradePrint {
            price: parse_num(&t.p).ok()?,
            qty: parse_num(&t.q).ok()?,
            sell: t.m,
            at: t.time,
        }));
    }
    let d: Depth = serde_json::from_value(frame.data).ok()?;
    let levels = |side: &[[String; 2]]| -> Option<Vec<[f64; 2]>> {
        side.iter().map(|[p, q]| Some([parse_num(p).ok()?, parse_num(q).ok()?])).collect()
    };
    Some(DepthEvent::Book(Arc::new(OrderBook {
        bids: levels(&d.bids)?,
        asks: levels(&d.asks)?,
        at: now_ms(),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_book_and_trade_frames() {
        let book = r#"{"stream":"btcusdt@depth20@100ms","data":{"lastUpdateId":160,"bids":[["49000.10","1.5"],["48999.00","0.2"]],"asks":[["49000.20","0.7"]]}}"#;
        let Some(DepthEvent::Book(b)) = parse(book) else { panic!("book") };
        assert_eq!(b.bids, vec![[49000.1, 1.5], [48999.0, 0.2]]);
        assert_eq!(b.asks, vec![[49000.2, 0.7]]);

        let trade = r#"{"stream":"btcusdt@aggTrade","data":{"e":"aggTrade","E":1700000000001,"s":"BTCUSDT","a":5,"p":"49000.10","q":"2.0","f":1,"l":3,"T":1700000000000,"m":true}}"#;
        let Some(DepthEvent::Trade(t)) = parse(trade) else { panic!("trade") };
        assert_eq!((t.price, t.qty, t.sell, t.at), (49000.1, 2.0, true, 1_700_000_000_000));
        assert!(parse("{}").is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn an_idle_pair_closes_after_the_linger() {
        let hub = DepthHub::binance("ws://127.0.0.1:9");
        let watch = hub.watch("BTCUSDT");
        assert!(!hub.done("btcusdt"), "watched");
        drop(watch);
        assert!(!hub.done("btcusdt"), "just left; lingers");
        tokio::time::advance(LINGER).await;
        assert!(hub.done("btcusdt"), "idle long enough");
        let again = hub.watch("BTCUSDT");
        assert!(!hub.done("btcusdt"), "a new viewer starts fresh");
        drop(again);
    }
}
