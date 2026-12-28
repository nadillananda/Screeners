# Performance

Load test results (PRD 0.4 D4), measured with
[`tools/loadtest`](../tools/loadtest/README.md).

## 2026-12-28, one laptop

**Setup.** Apple M1, 8 cores, 8 GB. Docker Desktop with 8 CPUs and 4 GB.
The full Compose stack (Caddy, server, Postgres) with Binance only: 802
pairs, 200 of them with candles and indicators. The load generator ran on
the same machine and connected through Caddy, so the server shared the CPU
with Caddy and the generator. Each client sent what a fresh browser sends:
the default screen (volume over 1M, sorted by 24h change, 100 rows) with
the default columns. Clients were opened at 250 a second, then measured for
120 seconds. Delay was read from 20 clients that decode every message, and
only for changes to rows they already showed.

| | 1,000 clients | 5,000 clients |
|---|---|---|
| Connected / failed | 1,000 / 0 | 5,000 / 0 |
| Messages per second, all clients | 4,092 | 5,924 |
| Messages per client per second | 4.1 | 1.2 |
| Bytes per client per second | 5.9 KB | 4.6 KB |
| Total sent | 47 Mbit/s | 183 Mbit/s |
| First screen after connecting, p50 / p95 | 108 / 163 ms | 265 / 1,143 ms |
| Delay from the exchange, p50 / p95 | 245 / 1,053 ms | 1,543 / 4,804 ms |
| Server's own share of the delay, mean | 37 ms | 436 ms |
| Server CPU | 1.4 cores | 4.9 cores |
| Server memory, before / peak | 57 / 260 MB | 260 / 1,206 MB |

Byte counts are before WebSocket compression.

**What this says.**

- 1,000 clients are comfortable. The server's own share of the delay stays
  near 40 ms; most of the delay is the exchange's own update rhythm
  (Binance's ticker stream sends once a second) plus the 250 ms snapshot
  tick.
- At 5,000 clients everyone stays connected, but the server falls behind:
  its own share grows to about 0.4 s and clients get fewer, larger updates
  (each one carries the newest values, so nothing is lost, only merged).
- The PRD's target of p95 under 500 ms from exchange to screen is not met
  even at 1,000 clients (1.05 s). With one probe tab and no load, the same
  build measured 242 ms p50 and 983 ms p95. Part of the slow tail is
  Binance's once-a-second ticker; part is the snapshot tick.

**Next steps, in order of likely payoff.**

1. Share work between clients with the same screen. Today every client
   filters, sorts and diffs the snapshot itself, so 5,000 clients on the
   default screen do the same work 5,000 times, four times a second.
   Computing each distinct screen's update once per snapshot and sending
   the same encoded bytes to every client on it should cut most of the CPU.
2. Turn on WebSocket compression (permessage-deflate) for the larger
   messages; 183 Mbit/s uncompressed is a lot for one small server.
3. Revisit the 250 ms snapshot tick against the latency target once (1) is
   done.

**How to repeat.**

```sh
ulimit -n 12000
MAX_WS_PER_IP=6000 docker compose up -d --build
node tools/loadtest/loadtest.mjs --clients 1000 --seconds 120 --ramp 250
node tools/loadtest/loadtest.mjs --clients 5000 --seconds 120 --ramp 250
```

The server's own numbers are at `http://127.0.0.1:9100/metrics` while it
runs.
