//! Prometheus metrics on their own address (`METRICS_ADDR`), which Caddy
//! does not route to, so they never reach the public site (PRD 0.4 D1).

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use axum::Router;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::get;
use screeners_core::FuturesBoard;
use screeners_core::metrics::{EXCHANGE_ORDER, Histogram, METRICS};
use screeners_engine::Snapshot;
use tokio::sync::watch;

#[derive(Clone)]
struct Sources {
    snapshots: watch::Receiver<Arc<Snapshot>>,
    futures: Option<watch::Receiver<Arc<FuturesBoard>>>,
    /// Exchanges this server runs, so idle ones are not reported.
    exchanges: Vec<screeners_core::Exchange>,
}

pub async fn serve(
    addr: SocketAddr,
    snapshots: watch::Receiver<Arc<Snapshot>>,
    futures: Option<watch::Receiver<Arc<FuturesBoard>>>,
    exchanges: Vec<screeners_core::Exchange>,
) {
    let app = Router::new().route("/metrics", get(metrics)).with_state(Sources {
        snapshots,
        futures,
        exchanges,
    });
    match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => {
            tracing::info!(%addr, "metrics listening");
            if let Err(err) = axum::serve(listener, app).await {
                tracing::warn!(%err, "metrics server stopped");
            }
        }
        Err(err) => tracing::warn!(%addr, %err, "metrics address not available"),
    }
}

async fn metrics(State(src): State<Sources>) -> impl IntoResponse {
    let snap = src.snapshots.borrow().clone();
    let board = src.futures.as_ref().map(|b| b.borrow().clone());
    let body = render(&snap, board.as_deref(), &src.exchanges);
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], body)
}

fn render(
    snap: &Snapshot,
    board: Option<&FuturesBoard>,
    exchanges: &[screeners_core::Exchange],
) -> String {
    let m = &METRICS;
    let mut out = String::new();
    let mut metric = |name: &str, kind: &str, help: &str, lines: &[(String, f64)]| {
        let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
        for (labels, v) in lines {
            let _ = writeln!(out, "{name}{labels} {v}");
        }
    };
    let one = |v: f64| vec![(String::new(), v)];
    metric(
        "screeners_ws_clients",
        "gauge",
        "Open WebSocket connections.",
        &one(m.ws_clients.load(Ordering::Relaxed) as f64),
    );
    metric(
        "screeners_ws_messages_sent_total",
        "counter",
        "Messages sent to WebSocket clients.",
        &one(m.ws_messages.load(Ordering::Relaxed) as f64),
    );
    metric(
        "screeners_ws_bytes_sent_total",
        "counter",
        "Bytes sent to WebSocket clients, before compression.",
        &one(m.ws_bytes.load(Ordering::Relaxed) as f64),
    );
    metric(
        "screeners_snapshots_total",
        "counter",
        "Snapshots published by the engine.",
        &one(m.snapshots.load(Ordering::Relaxed) as f64),
    );
    metric(
        "screeners_snapshot_rows",
        "gauge",
        "Rows in the latest snapshot.",
        &one(m.snapshot_rows.load(Ordering::Relaxed) as f64),
    );
    let by_exchange = |f: &dyn Fn(screeners_core::Exchange) -> f64| -> Vec<(String, f64)> {
        EXCHANGE_ORDER
            .iter()
            .filter(|e| exchanges.contains(e))
            .map(|&e| (format!("{{exchange=\"{}\"}}", e.as_str()), f(e)))
            .collect()
    };
    metric(
        "screeners_feed_connected",
        "gauge",
        "1 while the exchange feed is connected.",
        &by_exchange(&|e| f64::from(u8::from(snap.connected.contains(&e)))),
    );
    metric(
        "screeners_feed_disconnects_total",
        "counter",
        "Times the exchange feed dropped.",
        &by_exchange(&|e| m.disconnects(e) as f64),
    );
    metric(
        "screeners_feed_delay_seconds",
        "gauge",
        "Receive time minus the exchange's event time for the last ticker (includes clock differences).",
        &by_exchange(&|e| m.feed_delay_ms(e) as f64 / 1000.0),
    );
    if let Some(board) = board {
        let lines: Vec<(String, f64)> = board
            .sources
            .iter()
            .map(|s| (format!("{{venue=\"{}\"}}", s.venue.as_str()), f64::from(u8::from(s.ok))))
            .collect();
        metric(
            "screeners_futures_source_ok",
            "gauge",
            "1 when the futures source answered on its last read.",
            &lines,
        );
    }
    histogram(
        &mut out,
        "screeners_snapshot_build_seconds",
        "Time to build one snapshot.",
        &m.snapshot_build,
    );
    histogram(
        &mut out,
        "screeners_send_delay_seconds",
        "From a snapshot being published to the update built from it being sent: the server's share of the delay.",
        &m.send_delay,
    );
    process(&mut out);
    out
}

fn histogram(out: &mut String, name: &str, help: &str, h: &Histogram) {
    let (buckets, sum, count) = h.read();
    let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} histogram");
    for (bound, n) in h.bounds.iter().zip(buckets) {
        let _ = writeln!(out, "{name}_bucket{{le=\"{bound}\"}} {n}");
    }
    let _ = writeln!(
        out,
        "{name}_bucket{{le=\"+Inf\"}} {count}\n{name}_sum {sum}\n{name}_count {count}"
    );
}

/// Memory and CPU from /proc on Linux; nothing elsewhere.
fn process(out: &mut String) {
    if let Some(kb) = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("VmRSS:"))
            .and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok())
    }) {
        let _ = writeln!(
            out,
            "# HELP process_resident_memory_bytes Resident memory.\n# TYPE process_resident_memory_bytes gauge\nprocess_resident_memory_bytes {}",
            kb * 1024.0
        );
    }
    // Fields 14 and 15 of /proc/self/stat are user and system time in ticks
    // (100 a second on Linux), after the command name in parentheses.
    if let Some(ticks) = std::fs::read_to_string("/proc/self/stat").ok().and_then(|s| {
        let rest = s.rsplit_once(')')?.1;
        let f: Vec<&str> = rest.split_whitespace().collect();
        Some(f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?)
    }) {
        let _ = writeln!(
            out,
            "# HELP process_cpu_seconds_total CPU time used.\n# TYPE process_cpu_seconds_total counter\nprocess_cpu_seconds_total {}",
            ticks / 100.0
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_prometheus_text() {
        METRICS.snapshot_build.observe(0.003);
        let text = render(&Snapshot::default(), None, &[screeners_core::Exchange::Binance]);
        assert!(text.contains("# TYPE screeners_ws_clients gauge\nscreeners_ws_clients "));
        assert!(text.contains("screeners_feed_connected{exchange=\"binance\"} 0"));
        assert!(!text.contains("exchange=\"kraken\""), "only exchanges this server runs");
        assert!(text.contains("screeners_snapshot_build_seconds_bucket{le=\"+Inf\"}"));
        assert!(text.contains("screeners_snapshot_build_seconds_count "));
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let value = line.rsplit_once(' ').map(|(_, v)| v);
            assert!(value.is_some_and(|v| v.parse::<f64>().is_ok()), "bad line: {line}");
        }
    }
}
