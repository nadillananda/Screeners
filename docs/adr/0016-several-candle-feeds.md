# 0016. Several candle feeds per connection

Status: Accepted, 2026-12-26. Extends 0004.

## Context

A browser used to follow one live candle feed: the chart it had open.
Layouts with several charts and coins compared on one chart need several
feeds at the same time, on the one WebSocket the page already has.

## Decision

- A new client message, `watch_candles_set { streams }`, names every feed
  the page wants. It replaces the previous set; the server keeps feeds that
  are still wanted, drops the others first, then opens the new ones. The
  old `watch_candles` and `unwatch_candles` stay as a set of one and an
  empty set.
- At most 8 feeds per connection (`MAX_CANDLE_STREAMS`). A larger set is
  refused with an error, so one client cannot make the server hold many
  upstream streams.
- The browser counts who uses each feed (`stream.watch` returns a release
  function) and sends one set message per burst of changes, so opening a
  four-chart layout is one message, not four.
- The server sends each charted pair's row once per change, even when two
  charts show the same pair.

## Consequences

- Compare lines and extra charts reuse the shared upstream streams in
  `KlineHub`, so several people watching the same coin still cost one
  exchange subscription.
- A page over the cap keeps its first feeds; the main chart is always
  asked for first.
