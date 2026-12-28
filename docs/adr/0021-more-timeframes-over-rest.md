# 0021. More timeframes over REST, not more streams

Status: Accepted, 2026-12-28.

## Context

PRD 0.4 adds RSI 14 on 15m, 4h and 1d, distance from the 50- and 200-day
EMA, and price change over 1h, 4h, 7d and 30d. Today the feed follows two
live candle streams per top pair (the 1h table timeframe and 1m), over one
WebSocket per exchange. Following three more timeframes live would mean
about 1,000 streams for 200 pairs on Binance, near its limit per
connection, and similar loads on exchanges we cannot test from here.

## Decision

- **Streams stay as they are.** The table timeframe and 1-minute bars are
  still followed live. 1-minute bars now load an hour of history at start,
  for the 1-hour change and buy share, whether or not storage is on.
- **Other timeframes over REST.** 15m (200 bars), 4h (200) and 1d (365)
  load at start, then each pair fetches its newest bars just after each bar
  closes. A fixed spread of 2 to 32 seconds per pair keeps 200 pairs from
  asking at once.
- **Live values from the price.** RSI and EMA on those timeframes use the
  live price as the close of the bar still open, the same way the 1h
  columns use the open bar.
- **REST calls are paced per exchange** (`SpotApi::rest_gap`) to stay under
  half of each published limit. Startup loads about 1,000 requests for 200
  Binance pairs, at a 40 ms gap.
- **Changes are honest about gaps.** A change uses the newest bar that
  closed at least the window ago, and gives no value if that bar is not
  next to the cutoff (history too short, or a gap).
- `EXTRA_TIMEFRAMES=off` skips the extra timeframes.

## Consequences

- No new upstream connections or streams on any exchange.
- 15m, 4h and 1d values are up to a bar's spread late at each close (at
  most about 30 seconds), and in between follow the live price.
- Startup takes about 40 seconds to fill every column for 200 pairs.
- Buy share needs taker volume, which only Binance candles carry; other
  exchanges show no value.
