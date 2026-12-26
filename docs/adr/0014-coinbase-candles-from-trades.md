# 0014. Coinbase candles built from trades

Status: Accepted, 2026-12-26. Builds on 0009.

## Context

Every other exchange we support streams candles. Coinbase Exchange's public
WebSocket feed does not: it has tickers and trades (`matches`), and REST
candles in six sizes (1m, 5m, 15m, 1h, 6h, 1d). It also has no REST call
that returns every product's 24-hour numbers at once.

## Decision

- **Live bars from trades.** The Coinbase stream protocol subscribes to
  `matches` once per product, however many timeframes are watched, and
  folds every trade into the open bar of each watched timeframe.
- **The bar that was already open.** When watching starts in the middle of
  a bar, the trades before that are unknown. That bar waits, collecting new
  trades, until a REST candle for it arrives. The feed hands one over right
  after loading history, and the chart service after fetching the newest
  page (`KlineHub::seed`). The REST candle covers the bar up to the moment
  it was requested; collected trades from after that moment are added on
  top. If a REST answer from during the bar had no candle for it yet
  (Coinbase's newest REST candle can lag about a minute), the bar starts
  from the trades alone. A bar that never gets a seed is dropped when the
  next one starts, and that next one is complete from its first trade.
- **History** uses REST candles, 300 per request. 30m, 4h and 1w bars are
  merged from 15m, 1h and 1d ones. Weeks start on Monday 00:00 UTC
  (`Interval::bucket_start`), like on the other exchanges. Calls are spaced
  at five per second, half of the public limit.
- **Tickers** come from the `ticker` channel, which sends each product's
  latest numbers right after subscribing. The startup snapshot (needed to
  pick the busiest pairs) is a short-lived subscription that collects those
  first messages. Coinbase reports base volume only, so quote volume is
  base volume times the last price.
- The shared runner now closes the bar that history ended with when the
  next bar starts, even if no live update for it came first. This helps
  every exchange that does not flag bars as final.

## Consequences

- The open bar can differ slightly from Coinbase's own numbers: trades that
  happen while the REST request is in flight may be counted twice or not at
  all. Closed bars in history come from REST and are exact.
- One trade feed per product means busy products cost more messages than a
  candle stream would. With the default 200 tracked pairs this stays well
  inside what one connection carries.
- Coinbase is off by default like the other extra exchanges. It passed the
  live check on 2026-12-26: 420 pairs, tickers, history paging, and live
  1m candles built from trades.
