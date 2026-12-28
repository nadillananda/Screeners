//! Process-wide counters for the Prometheus endpoint (PRD 0.4 D1). Plain
//! atomics, so any crate can count without locks or extra dependencies;
//! the server renders them in Prometheus text format.

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use crate::Exchange;

const EXCHANGES: usize = 5;

fn slot(e: Exchange) -> usize {
    match e {
        Exchange::Binance => 0,
        Exchange::Coinbase => 1,
        Exchange::Kraken => 2,
        Exchange::Okx => 3,
        Exchange::Bybit => 4,
    }
}

pub const EXCHANGE_ORDER: [Exchange; EXCHANGES] =
    [Exchange::Binance, Exchange::Coinbase, Exchange::Kraken, Exchange::Okx, Exchange::Bybit];

/// A histogram with fixed upper bounds in seconds.
pub struct Histogram {
    pub bounds: &'static [f64],
    counts: [AtomicU64; 12],
    /// Sum in microseconds.
    sum_us: AtomicU64,
    count: AtomicU64,
}

impl Histogram {
    const fn new(bounds: &'static [f64]) -> Self {
        Self {
            bounds,
            counts: [const { AtomicU64::new(0) }; 12],
            sum_us: AtomicU64::new(0),
            count: AtomicU64::new(0),
        }
    }

    pub fn observe(&self, seconds: f64) {
        let s = seconds.max(0.0);
        if let Some(i) = self.bounds.iter().position(|b| s <= *b) {
            self.counts[i].fetch_add(1, Ordering::Relaxed);
        }
        self.sum_us.fetch_add((s * 1e6) as u64, Ordering::Relaxed);
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    /// Cumulative bucket counts (one per bound), sum in seconds, and count.
    pub fn read(&self) -> (Vec<u64>, f64, u64) {
        let mut total = 0;
        let buckets = (0..self.bounds.len())
            .map(|i| {
                total += self.counts[i].load(Ordering::Relaxed);
                total
            })
            .collect();
        (
            buckets,
            self.sum_us.load(Ordering::Relaxed) as f64 / 1e6,
            self.count.load(Ordering::Relaxed),
        )
    }
}

pub struct Metrics {
    pub ws_clients: AtomicI64,
    pub ws_messages: AtomicU64,
    pub ws_bytes: AtomicU64,
    pub snapshots: AtomicU64,
    pub snapshot_rows: AtomicI64,
    /// Time to build one snapshot.
    pub snapshot_build: Histogram,
    /// From a snapshot being published to an update built from it going
    /// out on a socket: the server's own share of the delay.
    pub send_delay: Histogram,
    disconnects: [AtomicU64; EXCHANGES],
    /// Receive time minus the exchange's event time of the last ticker, ms.
    feed_delay_ms: [AtomicI64; EXCHANGES],
}

const BUILD_BOUNDS: &[f64] = &[0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0];
const SEND_BOUNDS: &[f64] = &[0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0];

pub static METRICS: Metrics = Metrics {
    ws_clients: AtomicI64::new(0),
    ws_messages: AtomicU64::new(0),
    ws_bytes: AtomicU64::new(0),
    snapshots: AtomicU64::new(0),
    snapshot_rows: AtomicI64::new(0),
    snapshot_build: Histogram::new(BUILD_BOUNDS),
    send_delay: Histogram::new(SEND_BOUNDS),
    disconnects: [const { AtomicU64::new(0) }; EXCHANGES],
    feed_delay_ms: [const { AtomicI64::new(0) }; EXCHANGES],
};

impl Metrics {
    pub fn feed_disconnected(&self, e: Exchange) {
        self.disconnects[slot(e)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn disconnects(&self, e: Exchange) -> u64 {
        self.disconnects[slot(e)].load(Ordering::Relaxed)
    }

    pub fn set_feed_delay(&self, e: Exchange, ms: i64) {
        self.feed_delay_ms[slot(e)].store(ms, Ordering::Relaxed);
    }

    pub fn feed_delay_ms(&self, e: Exchange) -> i64 {
        self.feed_delay_ms[slot(e)].load(Ordering::Relaxed)
    }

    pub fn sent(&self, bytes: usize) {
        self.ws_messages.fetch_add(1, Ordering::Relaxed);
        self.ws_bytes.fetch_add(bytes as u64, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histograms_add_up() {
        static H: Histogram = Histogram::new(&[0.01, 0.1, 1.0]);
        H.observe(0.005);
        H.observe(0.05);
        H.observe(0.05);
        H.observe(5.0);
        let (buckets, sum, count) = H.read();
        assert_eq!(buckets, vec![1, 3, 3], "the 5 s one is only in +Inf");
        assert_eq!(count, 4);
        assert!((sum - 5.105).abs() < 1e-6);
    }
}
