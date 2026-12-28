//! Live candles built from trades.
//!
//! Coinbase's public feed has no candle channel, so every watched
//! (product, timeframe) gets a bar that each trade from the `matches`
//! channel updates. A bar that was already open when watching began is
//! missing the trades from before that. It waits, collecting new trades,
//! until a REST candle for it arrives (the "seed", sent by whoever just
//! loaded history): the REST candle covers the bar up to when it was
//! requested, and the collected trades after that time are added on top.
//! A bar that waits for its whole life is dropped; the next one is complete
//! from its first trade.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use screeners_core::{Candle, Interval};
use serde_json::json;

use super::wire::{Trade, WsMessage};
use crate::hub::StreamProtocol;
use crate::now_ms;

/// Trades kept per bar while it waits for its seed.
const MAX_WAITING_TRADES: usize = 50_000;
/// A seed is kept this long for a stream that is watched right after it.
const SEED_TTL_MS: i64 = 60_000;
/// How often to renew the heartbeat subscription that keeps quiet
/// connections busy.
const HEARTBEAT_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq)]
enum Bar {
    /// Already open when watching began; trades wait for the seed.
    Waiting { open_time: i64, trades: Vec<Trade> },
    /// Every trade since the bar opened is counted. `None` until the first.
    Known { open_time: i64, candle: Option<Candle> },
}

impl Bar {
    fn open_time(&self) -> i64 {
        match self {
            Self::Waiting { open_time, .. } | Self::Known { open_time, .. } => *open_time,
        }
    }
}

/// The bars of every watched stream. No I/O, so it is tested directly.
#[derive(Default)]
struct TradeBars {
    /// Product id to its watched timeframes.
    bars: HashMap<String, Vec<(Interval, Bar)>>,
    /// Newest REST candle per stream and when it was requested.
    seeds: HashMap<(String, Interval), (Candle, i64)>,
}

impl TradeBars {
    /// Starts, or after a reconnect restarts, a stream at `now`.
    fn watch(&mut self, product: &str, interval: Interval, now: i64) {
        let open_time = interval.bucket_start(now);
        let bar = match self.seeds.get(&(product.to_string(), interval)) {
            // REST answered during this bar, just before the subscription:
            // start from its candle, or from nothing when it had none for
            // this bar yet (Coinbase's newest REST candle can lag a minute).
            Some((candle, asked)) if *asked >= open_time && now - asked < SEED_TTL_MS => {
                Bar::Known { open_time, candle: (candle.open_time == open_time).then_some(*candle) }
            }
            _ => Bar::Waiting { open_time, trades: Vec::new() },
        };
        let list = self.bars.entry(product.to_string()).or_default();
        list.retain(|(i, _)| *i != interval);
        list.push((interval, bar));
    }

    /// Stops a stream. Returns true when no timeframe of the product is
    /// left, so its trades can be unsubscribed.
    fn unwatch(&mut self, product: &str, interval: Interval) -> bool {
        let Some(list) = self.bars.get_mut(product) else { return true };
        list.retain(|(i, _)| *i != interval);
        if list.is_empty() {
            self.bars.remove(product);
            return true;
        }
        false
    }

    /// Applies one trade to every watched timeframe of its product and
    /// returns the bars that changed.
    fn trade(&mut self, product: &str, t: Trade) -> Vec<(Interval, Candle)> {
        let Some(list) = self.bars.get_mut(product) else { return Vec::new() };
        let mut out = Vec::new();
        for (interval, bar) in list.iter_mut() {
            let open_time = interval.bucket_start(t.at);
            let current = bar.open_time();
            if open_time > current {
                // A new bar: complete from its first trade.
                let candle = add(None, open_time, t);
                *bar = Bar::Known { open_time, candle: Some(candle) };
                out.push((*interval, candle));
            } else if open_time == current {
                match bar {
                    Bar::Known { candle, .. } => {
                        let next = add(*candle, open_time, t);
                        *candle = Some(next);
                        out.push((*interval, next));
                    }
                    Bar::Waiting { trades, .. } => {
                        if trades.len() < MAX_WAITING_TRADES {
                            trades.push(t);
                        }
                    }
                }
            }
            // Older than the current bar: a late trade, already too late.
        }
        out
    }

    /// Completes a waiting bar from its REST candle, requested at `asked`.
    /// Returns the bar to pass on, if any.
    fn seed(
        &mut self,
        product: &str,
        interval: Interval,
        candle: Candle,
        asked: i64,
        now: i64,
    ) -> Option<Candle> {
        self.seeds.retain(|_, (_, at)| now - *at < SEED_TTL_MS);
        self.seeds.insert((product.to_string(), interval), (candle, asked));
        let current = candle.open_time == interval.bucket_start(now);
        // Not subscribed upstream yet: `watch` will start from this seed.
        // Passing it on now gives a viewer its first candle straight away.
        let Some(list) = self.bars.get_mut(product) else { return current.then_some(candle) };
        let Some((_, bar)) = list.iter_mut().find(|(i, _)| *i == interval) else {
            return current.then_some(candle);
        };
        let Bar::Waiting { open_time, trades } = bar else { return None };
        let open_time = *open_time;
        let (mut built, counted_from) = if candle.open_time == open_time {
            // The REST bar holds everything up to the request.
            (Some(candle), asked)
        } else if candle.open_time < open_time {
            // Nothing traded in this bar before the request.
            (None, i64::MIN)
        } else {
            // History is already past the waiting bar; the next trade
            // starts a complete one.
            return None;
        };
        for t in trades.iter().filter(|t| t.at >= counted_from) {
            built = Some(add(built, open_time, *t));
        }
        *bar = Bar::Known { open_time, candle: built };
        built
    }
}

fn add(candle: Option<Candle>, open_time: i64, t: Trade) -> Candle {
    match candle {
        Some(mut c) => {
            c.high = c.high.max(t.price);
            c.low = c.low.min(t.price);
            c.close = t.price;
            c.volume += t.size;
            c
        }
        None => Candle {
            open_time,
            open: t.price,
            high: t.price,
            low: t.price,
            close: t.price,
            volume: t.size,
            taker_buy_volume: None,
        },
    }
}

/// `BTC-USD@1h` to its product and timeframe.
fn split_name(name: &str) -> Option<(&str, Interval)> {
    let (product, interval) = name.rsplit_once('@')?;
    Some((product, interval.parse().ok()?))
}

/// The `matches` channel, turned into candles.
pub(super) struct CoinbaseTrades {
    ws_url: String,
    bars: Mutex<TradeBars>,
}

impl CoinbaseTrades {
    pub(super) fn new(ws_url: String) -> Self {
        Self { ws_url, bars: Mutex::default() }
    }

    fn bars(&self) -> std::sync::MutexGuard<'_, TradeBars> {
        self.bars.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl StreamProtocol for CoinbaseTrades {
    fn url(&self) -> String {
        self.ws_url.clone()
    }

    fn stream_name(&self, native: &str, interval: Interval) -> String {
        format!("{native}@{}", interval.as_str())
    }

    /// One trade feed per product, shared by its timeframes: subscribe it
    /// with the first timeframe, unsubscribe it with the last.
    fn control(&self, subscribe: bool, names: &[String], _id: u64) -> Vec<String> {
        let now = now_ms();
        let mut bars = self.bars();
        let mut products: Vec<&str> = Vec::new();
        for name in names {
            let Some((product, interval)) = split_name(name) else { continue };
            let changed = if subscribe {
                bars.watch(product, interval, now);
                true
            } else {
                bars.unwatch(product, interval)
            };
            if changed && !products.contains(&product) {
                products.push(product);
            }
        }
        if products.is_empty() {
            return Vec::new();
        }
        let kind = if subscribe { "subscribe" } else { "unsubscribe" };
        vec![json!({ "type": kind, "product_ids": products, "channels": ["matches"] }).to_string()]
    }

    fn parse(&self, text: &str) -> Vec<(String, Candle, bool)> {
        let m = match serde_json::from_str::<WsMessage>(text) {
            Ok(WsMessage::Match(m)) => m,
            Ok(WsMessage::Error { message, reason }) => {
                tracing::warn!(%message, %reason, "coinbase: trade feed error");
                return Vec::new();
            }
            _ => return Vec::new(),
        };
        let Ok(trade) = m.trade() else { return Vec::new() };
        self.bars()
            .trade(&m.product_id, trade)
            .into_iter()
            .map(|(interval, candle)| (self.stream_name(&m.product_id, interval), candle, false))
            .collect()
    }

    fn seed(&self, name: &str, candle: Candle, as_of_ms: i64) -> Vec<(String, Candle, bool)> {
        let Some((product, interval)) = split_name(name) else { return Vec::new() };
        self.bars()
            .seed(product, interval, candle, as_of_ms, now_ms())
            .map(|c| vec![(name.to_string(), c, false)])
            .unwrap_or_default()
    }

    /// Quiet products can go minutes without a trade. A heartbeat channel
    /// sends a message every second, so the connection never sits idle.
    fn keepalive(&self) -> Option<(Duration, String)> {
        let msg = json!({
            "type": "subscribe",
            "channels": [{ "name": "heartbeat", "product_ids": ["BTC-USD"] }],
        });
        Some((HEARTBEAT_EVERY, msg.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;
    /// 2026-12-23 10:00 UTC, the start of an hour.
    const T0: i64 = 1_798_020_000_000;

    fn trade(at: i64, price: f64, size: f64) -> Trade {
        Trade { at, price, size }
    }

    fn candle(open_time: i64, open: f64, high: f64, low: f64, close: f64, volume: f64) -> Candle {
        Candle { open_time, open, high, low, close, volume, taker_buy_volume: None }
    }

    #[test]
    fn a_bar_open_at_watch_time_waits_for_its_seed() {
        let mut b = TradeBars::default();
        b.watch("BTC-USD", Interval::H1, T0 + 30 * MIN);
        assert!(b.trade("BTC-USD", trade(T0 + 31 * MIN, 101.0, 1.0)).is_empty());
        assert!(b.trade("BTC-USD", trade(T0 + 33 * MIN, 99.0, 2.0)).is_empty());
        // REST, asked at minute 32, has the bar up to then.
        let rest = candle(T0, 100.0, 105.0, 98.0, 101.0, 10.0);
        let seeded = b.seed("BTC-USD", Interval::H1, rest, T0 + 32 * MIN, T0 + 34 * MIN);
        // Only the trade after the request is added.
        assert_eq!(seeded, Some(candle(T0, 100.0, 105.0, 98.0, 99.0, 12.0)));
        let next = b.trade("BTC-USD", trade(T0 + 35 * MIN, 106.0, 0.5));
        assert_eq!(next, vec![(Interval::H1, candle(T0, 100.0, 106.0, 98.0, 106.0, 12.5))]);
    }

    #[test]
    fn the_next_bar_is_complete_from_its_first_trade() {
        let mut b = TradeBars::default();
        b.watch("BTC-USD", Interval::M1, T0 + 10_000);
        assert!(b.trade("BTC-USD", trade(T0 + 20_000, 1.0, 1.0)).is_empty());
        // No seed came. The waiting bar is dropped when the next one starts.
        let out = b.trade("BTC-USD", trade(T0 + MIN + 1, 2.0, 3.0));
        assert_eq!(out, vec![(Interval::M1, candle(T0 + MIN, 2.0, 2.0, 2.0, 2.0, 3.0))]);
        // A seed for an older bar changes nothing now.
        let old = candle(T0, 1.0, 1.0, 1.0, 1.0, 1.0);
        assert_eq!(b.seed("BTC-USD", Interval::M1, old, T0, T0 + MIN + 2), None);
    }

    #[test]
    fn a_seed_from_before_the_bar_counts_every_waiting_trade() {
        let mut b = TradeBars::default();
        b.watch("ETH-USD", Interval::M5, T0 + 1_000);
        b.trade("ETH-USD", trade(T0 + 2_000, 10.0, 1.0));
        b.trade("ETH-USD", trade(T0 + 3_000, 11.0, 1.0));
        // REST's newest bar is the previous one: nothing traded here before.
        let prev = candle(T0 - 5 * MIN, 9.0, 9.0, 9.0, 9.0, 4.0);
        let seeded = b.seed("ETH-USD", Interval::M5, prev, T0 + 2_500, T0 + 4_000);
        assert_eq!(seeded, Some(candle(T0, 10.0, 11.0, 10.0, 11.0, 2.0)));
    }

    #[test]
    fn a_recent_seed_lets_a_new_watch_start_complete() {
        let mut b = TradeBars::default();
        let rest = candle(T0, 1.0, 2.0, 0.5, 1.5, 7.0);
        // Seeded before the subscription went out: passed on as is.
        assert_eq!(b.seed("SOL-USD", Interval::H1, rest, T0 + MIN, T0 + MIN), Some(rest));
        b.watch("SOL-USD", Interval::H1, T0 + MIN + 30_000);
        let out = b.trade("SOL-USD", trade(T0 + 3 * MIN, 1.6, 1.0));
        assert_eq!(out, vec![(Interval::H1, candle(T0, 1.0, 2.0, 0.5, 1.6, 8.0))]);
    }

    #[test]
    fn a_seed_without_the_current_bar_still_starts_it() {
        let mut b = TradeBars::default();
        // Asked during the 10:05 minute, but REST only had 10:04.
        let prev = candle(T0 + 4 * MIN, 5.0, 5.0, 5.0, 5.0, 1.0);
        assert_eq!(
            b.seed("BTC-USD", Interval::M1, prev, T0 + 5 * MIN + 2_000, T0 + 5 * MIN + 2_100),
            None
        );
        b.watch("BTC-USD", Interval::M1, T0 + 5 * MIN + 2_500);
        let out = b.trade("BTC-USD", trade(T0 + 5 * MIN + 3_000, 6.0, 2.0));
        assert_eq!(out, vec![(Interval::M1, candle(T0 + 5 * MIN, 6.0, 6.0, 6.0, 6.0, 2.0))]);
    }

    #[test]
    fn one_trade_updates_every_timeframe_of_its_product() {
        let mut b = TradeBars::default();
        b.watch("BTC-USD", Interval::M1, T0);
        b.watch("BTC-USD", Interval::H1, T0);
        b.watch("ETH-USD", Interval::M1, T0);
        // Watching at the very start of a bar still waits: trades from the
        // same millisecond may have come before the subscription.
        b.trade("BTC-USD", trade(T0 + MIN, 5.0, 1.0));
        let out = b.trade("BTC-USD", trade(T0 + 2 * MIN, 6.0, 1.0));
        assert_eq!(out.len(), 1, "the 1h bar is still waiting for its seed");
        assert_eq!(out[0].0, Interval::M1);
        assert!(!b.unwatch("BTC-USD", Interval::M1), "1h is still watched");
        assert!(b.unwatch("BTC-USD", Interval::H1));
    }

    #[test]
    fn control_shares_one_trade_feed_per_product() {
        let p = CoinbaseTrades::new("wss://ws-feed.exchange.coinbase.com".into());
        assert_eq!(p.stream_name("BTC-USD", Interval::H4), "BTC-USD@4h");
        let names = ["BTC-USD@1h".to_string(), "BTC-USD@1m".into(), "ETH-USD@1m".into()];
        let msgs = p.control(true, &names, 1);
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].contains(r#""product_ids":["BTC-USD","ETH-USD"]"#), "{}", msgs[0]);
        assert!(msgs[0].contains(r#""channels":["matches"]"#));
        // Dropping one of two timeframes keeps the product's feed.
        assert!(p.control(false, &["BTC-USD@1m".into()], 2).is_empty());
        let msgs = p.control(false, &["BTC-USD@1h".into()], 3);
        assert!(msgs[0].contains(r#""type":"unsubscribe""#) && msgs[0].contains("BTC-USD"));
        assert!(p.keepalive().is_some_and(|(_, m)| m.contains("heartbeat")));
    }

    #[test]
    fn parses_matches_and_skips_the_rest() {
        let p = CoinbaseTrades::new("wss://x".into());
        p.control(true, &["BTC-USD@1m".into()], 1);
        // The recorded trade is moved after "now", so it starts a new bar.
        let text = include_str!("../../tests/fixtures/coinbase_ws_match.json")
            .replace("2026-12-23T10:15:30.123456Z", "2099-01-01T00:00:30.123456Z");
        let out = p.parse(&text);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "BTC-USD@1m");
        assert_eq!(out[0].1.open_time, 4_070_908_800_000);
        assert_eq!((out[0].1.close, out[0].1.volume, out[0].2), (97012.34, 0.015, false));
        // last_match is an older trade sent on subscribe and must not count.
        let last = text.replace(r#""type": "match""#, r#""type": "last_match""#);
        assert!(p.parse(&last).is_empty());
        assert!(p.parse(r#"{"type":"heartbeat","product_id":"BTC-USD"}"#).is_empty());
    }
}
