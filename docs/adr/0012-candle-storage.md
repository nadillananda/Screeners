# 0012. Store closed candles and serve charts from them as a fallback

Status: Accepted, 2026-12-23. Builds on 0003.

## Context

Charts load history from the exchange's REST API through a short cache.
That fails when the exchange is unreachable, and it cannot give us our own
history for later features. The engine already sees every closed candle.

## Decision

- The engine sends closed 1-minute candles for the tracked pairs to a
  writer task over a bounded channel. If the channel is full, candles are
  dropped rather than slowing the engine down.
- The writer batches up to 1,000 rows or 5 seconds and inserts them with one
  `UNNEST` statement into the `candles_1m` hypertable (compressed after 2
  days, dropped after 30).
- Hourly and daily candles are TimescaleDB continuous aggregates over
  `candles_1m`, kept for good. Their refresh windows are 3 days, well inside
  the 30-day retention, because refreshing a range whose raw rows are gone
  would delete those buckets.
- The chart endpoint asks the exchange first. If that fails or returns
  nothing, it serves stored candles for 1m, 1h and 1d.
- `STORE_CANDLES=false` turns writing off.

## Consequences

- A chart still opens during an exchange outage, for the timeframes we
  store.
- Storage stays small: about 200 pairs × 1,440 rows a day, compressed after
  two days.
- Gaps appear where the server was down; nothing backfills them yet.
