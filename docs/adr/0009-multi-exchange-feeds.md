# 0009. One feed design for every exchange

Status: Accepted, 2026-12-23

## Context

The PRD asks for OKX, Bybit, Kraken and Coinbase next to Binance. Each
exchange names pairs, intervals and channels differently, and some details
matter for correctness:

- Binance, OKX and Bybit mark a candle as closed. Kraken does not; its
  stream just moves on to the next bar.
- Subscription limits, batch sizes and keepalive pings differ.
- Kraken calls bitcoin `XBT` and dogecoin `XDG`.

## Options

| Option | Good | Bad |
|---|---|---|
| A separate adapter per exchange, each with its own runner | Each one is free to do anything | Backfill, reconnect, top-N selection and candle sharing written five times, with five sets of bugs |
| A shared runner plus small per-exchange parts | Fixes land once; adapters are mostly parsing | The trait has to cover the odd ones out |
| A third-party aggregation library | Less code | Adds a dependency in the hottest path, usually with its own threading and error model |

## Decision

A shared runner in `crates/feeds/src/spot.rs` and three small traits or
types per exchange:

- `SpotApi`: list pairs, fetch tickers, fetch candles (with an end time for
  paging), and either stream or poll tickers.
- `StreamProtocol`: how to name a candle stream, build subscribe and
  unsubscribe messages, parse a frame and keep the socket alive. The
  `KlineHub` in `crates/feeds/src/hub.rs` is generic over it, so every
  exchange shares one upstream socket for table candles and charts, with
  reference counting and batched control messages.
- `Venue`: an enum over the adapters, so the server holds one type.

For exchanges without a closed flag, `Closer` treats the previous bar as
closed when a newer one starts, and drops late updates for bars it already
closed. History always loads before live updates are applied, and a
reconnect reloads it.

Only Binance is on by default. OKX, Bybit and Kraken are enabled with
`EXCHANGES`. Coinbase is left out for now: it has no public candle stream,
so it needs candles built from trades, which is a different design.

## Consequences

- Rows carry their exchange, so one coin listed on two exchanges shows as
  two rows. The screener has an exchange filter once more than one is live.
- Each adapter is tested against recorded message fixtures in
  `crates/feeds/tests/fixtures/`. Fixtures prove parsing, not that the
  exchange still answers the same way, so a scheduled GitHub Actions job
  (`live-exchanges.yml`) runs `examples/live_check.rs` against the real
  endpoints and tells network blocks apart from broken adapters.
- Adding an exchange means one module with parsing and naming, not a new
  pipeline.
