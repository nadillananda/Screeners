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

1. Share work between clients with the same screen. Done the same day;
   see below.
2. Turn on WebSocket compression (permessage-deflate) for the larger
   messages; 183 Mbit/s uncompressed is a lot for one small server.
3. Revisit the 250 ms snapshot tick against the latency target.

## 2026-12-28, after sharing screen updates

Same laptop and setup, after two changes (ADR 0022): each distinct
screen's update is built and encoded once per snapshot and the same bytes
go to every client at that snapshot, and each connection's socket buffers
are 16 KiB instead of 128 KiB. Futures data was also on for these runs.

| | 1,000 clients | 5,000 clients |
|---|---|---|
| Connected / failed | 1,000 / 0 | 4,997 / 3 |
| Messages per second, all clients | 4,283 | 15,877 |
| Messages per client per second | 4.3 | 3.2 |
| Bytes per client per second | 6.7 KB | 6.6 KB |
| Total sent | 54 Mbit/s | 266 Mbit/s |
| First screen after connecting, p50 / p95 | 174 / 316 ms | 152 / 1,094 ms |
| Delay from the exchange, p50 / p95 | 260 / 1,120 ms | 1,120 / 4,685 ms |
| Server's own share of the delay, mean | 8 ms | 76 ms |
| Server CPU | 0.29 cores | 1.9 cores |
| Server memory, before / peak | 37 / 135 MB | 135 / 440 MB |

Against the first runs:

- **1,000 clients:** CPU went from 1.4 cores to 0.3, peak memory from 260
  to 135 MB, and the server's own share of the delay from 37 to 8 ms.
- **5,000 clients:** CPU went from 4.9 cores to 1.9, peak memory from 1.2
  GB to 440 MB, and the server's own share from 436 to 76 ms. Clients now
  get 3.2 updates a second instead of 1.2, close to the 4 a second the
  snapshot tick allows.

**The 5,000-client runs are noisy on this laptop.** This one was the
best of three. A repeat a few minutes later, while macOS had 4.2 GB in swap,
had 309 failed connections and a p95 delay of 35 s, but the server's own
numbers stayed close (2.0 cores, 423 MB, 157 ms of its own delay). Its log
showed its outbound requests to exchanges timing out at the same time, so
the laptop as a whole, not the server, was the limit. Caddy alone held
about 1 GB with 5,000 connections. A run on separate machines would give
cleaner numbers.

**What this says.** The server now has room for 5,000 clients on the
default screen. The end-to-end delay is still above the PRD's 500 ms p95
target; at 1,000 clients nearly all of it is outside the server (8 ms of
1.1 s), mostly Binance's once-a-second ticker and the 250 ms snapshot
tick. Compression and the tick (steps 2 and 3 above) are next.

**How to repeat.**

```sh
ulimit -n 12000
MAX_WS_PER_IP=6000 docker compose up -d --build
node tools/loadtest/loadtest.mjs --clients 1000 --seconds 120 --ramp 250
node tools/loadtest/loadtest.mjs --clients 5000 --seconds 120 --ramp 250
```

The server's own numbers are at `http://127.0.0.1:9100/metrics` while it
runs.
