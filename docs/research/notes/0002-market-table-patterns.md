# 0002. Market table patterns that help people scan

| | |
|---|---|
| Author | @nadillananda (with Claude) |
| Date | 2026-12-23 |
| Sources | Two public CoinGlass pages viewed as a visitor; general UX practice |
| Status | Reviewed |

## Question

What makes a crypto market table quick to read for someone who opens it for
the first time?

## What we observed

Patterns, described in general terms. Nothing here copies a specific design.

| # | Pattern | Why it helps | Confidence |
|---|---|---|---|
| 1 | A thin strip of market-wide numbers above everything else | Answers "how is the market doing?" before any filtering | Confirmed |
| 2 | Percent cells tinted by size, not only colored text | Big movers stand out without reading every number | Confirmed |
| 3 | A star on each row and a way to show only starred coins | People come back for the same coins every day | Confirmed |
| 4 | Short segment tabs right above the table | One click to switch the universe instead of a dropdown | Confirmed |
| 5 | Search near the table with a keyboard shortcut hint | Finding one coin should not need filters | Confirmed |
| 6 | Separate "filters" and "customize columns" controls | Keeps the default view simple while allowing more | Confirmed |

## What we did not check

- Behavior on slow networks or reconnects.
- Mobile layouts in depth.

## Requirements for Screeners

- R1. Summary strip with breadth (pairs up vs down), 24h volume, an
  average-RSI momentum gauge in plain words, and quick links to BTC, ETH and
  SOL charts. **Done.**
- R2. Heat tint on the 24h change column, with the sign still in the text so
  color is never the only signal. **Done.**
- R3. Watchlist stars stored in the browser, plus a Watchlist tab. **Done.**
- R4. Quote tabs: USD, USDT, USDC, All. **Done.**
- R5. Search box with the `/` shortcut, server-side matching on base and
  quote. **Done.**
- R6. Filters behind a button with a count badge; a Columns menu to hide
  columns; plain-language help on every column header. **Done.**
- R7. Click a row (or press Enter) to open its chart. **Done.**

## Links

- PRD F1, F2, F3, F7
- 0001 (terms check)
