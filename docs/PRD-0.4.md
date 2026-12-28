# Screeners 0.4: QA fixes and market data

| | |
|---|---|
| Status | Approved to build on 2026-12-27; in progress (all six phases done) |
| Owner | @nadillananda |
| Written | 2026-12-27, from the QA pass of the same day |
| Builds on | [PRD.md](PRD.md), the main product requirements |
| Decisions | [ADR 0018](adr/0018-coin-and-market-data-sources.md), [ADR 0019](adr/0019-read-only-futures-data.md) |
| Research | [Note 0006](research/notes/0006-market-data-sources.md) |

## At a glance

- **Fix** the 21 bugs from the QA pass. The most serious one: the "Charting
  by TradingView" credit is hidden on every chart, and the chart library's
  license needs it shown.
- **Finish** what the main PRD promised but we skipped: indicators on more
  than one timeframe, one row per coin, alert options, metrics and a load
  test.
- **Add** the market data that sites like CoinGlass show and we lack: market
  cap, price change from 1 hour to 30 days, RSI and market heatmaps, global
  market numbers, the order book, large trades, and read-only futures data
  (funding rates, open interest, liquidations, long/short ratios).
- **Scope change:** the main PRD said "spot only". The app now also shows
  futures market data. It still never places orders or asks for API keys
  (ADR 0019).

The work ships in six phases, one pull request or two each (section 10).
The Status column below is updated as each one merges.

## Choices to check

Defaults picked for this release. Each is easy to change; say so in review.

| Choice | Default | Why |
|---|---|---|
| Futures data | On, from Hyperliquid, Binance, OKX and Bybit | Free public data. An exchange the server cannot reach shows as "not reachable" instead of failing |
| Stablecoins, fiat and gold | Hidden from the table, with a switch to show them | They crowd every list and barely move |
| Quote tabs | All, USDT, USDC, USD, Watchlist | "USD" used to mean three quotes at once |
| Most rows per screen | 1,000 (was 500) | Lets people reach every Binance pair |
| New columns shown by default | Market cap, 1h change, 7d change, RSI 4h | The rest are one click away under Columns |
| Credits | "Data from CoinGecko", "Fear & Greed from alternative.me" and the futures exchanges, next to the numbers | Their terms ask for it or welcome it |

## All items

| ID | Item | Priority | Phase | Status |
|---|---|---|---|---|
| A1 | Show the TradingView credit on charts | P0 | 1 | Done |
| A2 | Highlight the timeframe from a link | P1 | 1 | Done |
| A3 | Reach every row, not only the first 100 | P0 | 1 | Done |
| A4 | Prices with the exchange's own decimals | P1 | 1 | Done |
| A5 | No "No coins match" while the server starts | P1 | 1 | Done |
| A6 | Show clearly when the connection is lost | P1 | 1 | Done |
| A7 | Chart toolbar fits on one row | P1 | 1 | Done |
| A8 | Keep focus inside open dialogs | P1 | 1 | Done |
| A9 | Legend values for a new indicator right away | P2 | 1 | Done |
| A10 | No error when full screen is refused | P2 | 1 | Done |
| A11 | Exact matches first in coin search | P2 | 1 | Done |
| A12 | Helpful page for an unknown pair | P2 | 1 | Done |
| A13 | Reject control characters in screen names | P2 | 1 | Done |
| A14 | JSON for every API error | P2 | 1 | Done |
| A15 | Real robots.txt, icons and web app manifest | P1 | 1 | Done |
| A16 | Cache headers that survive a deploy | P1 | 1 | Done |
| A17 | No 401 errors in the console when signed out | P2 | 1 | Done |
| A18 | Light theme green meets contrast minimum | P2 | 1 | Done |
| A19 | Button names on phones, a heading per page | P2 | 1 | Done |
| A20 | Drop dead pairs, hide stablecoins and fiat | P1 | 1 | Done |
| A21 | Clear quote tabs | P2 | 1 | Done |
| A22 | Startup no longer times out on Binance's pair list | P1 | 1 | Done |
| B1 | Screener shortcut list and row density | P1 | 3 | Done |
| B2 | Indicators on 15m, 1h, 4h and 1d | P0 | 2 | Done |
| B3 | One row per coin | P1 | 3 | Done |
| B4 | Alerts: once or every time, with an end date | P1 | 6 | Done |
| B5 | Column groups | P2 | 2 | Done |
| C1 | Market cap and rank | P0 | 3 | Done |
| C2 | Price change over 1h, 4h, 7d and 30d | P0 | 2 | Done |
| C3 | Global numbers: market cap, dominance, Fear & Greed | P1 | 3 | Done |
| C4 | RSI heatmap | P1 | 3 | Done |
| C5 | Market heatmap | P1 | 3 | Done |
| C6 | Markets for this coin | P1 | 4 | Done |
| C7 | Order book | P1 | 4 | Done |
| C8 | Large trades | P1 | 4 | Done |
| C9 | Futures: funding, open interest, liquidations, long/short | P1 | 5 | Done |
| C10 | Buy pressure | P2 | 2 | Done |
| C11 | CSV export | P2 | 3 | Done |
| D1 | Prometheus metrics | P1 | 6 | Done |
| D2 | Latency probe | P1 | 6 | Done |
| D3 | Smaller updates | P1 | 2 | Done |
| D4 | Load test at 1,000 and 5,000 clients | P1 | 6 | Done |

P0 must ship in 0.4. P1 should ship. P2 ships if time allows.

## A. Bug fixes

Found in the QA pass of 2026-12-27 (headless Chrome, desktop and phone
widths, both themes, Binance live).

**A1. TradingView credit hidden on charts (P0).** Our Content-Security-Policy
(`style-src 'self'`) blocks the small inline style that Lightweight Charts
adds for its logo, so the logo ends up unstyled and out of sight under the
time axis. The library's license asks for this credit, and
THIRD_PARTY_NOTICES promises it stays visible.
Change: copy the logo rules into our own stylesheet, and allow that one
inline style by its hash in the CSP so the browser logs no error. A unit
test recomputes the hash from the installed library and fails when an
upgrade changes it.
Done when: the logo shows at the bottom left of every chart in both themes
and the chart page logs no CSP errors.

**A2. Timeframe from a link not highlighted (P1).** `?tf=4h` draws 4h
candles while the toolbar highlights the saved timeframe. The toolbar will
highlight what is on screen. Opening a link does not change the saved
default.

**A3. Only the first 100 rows (P0).** The status reads "100 of 803 matches"
and the other 703 cannot be reached. A "Show more" button under the table
loads 100 more rows at a time, and the server limit rises from 500 to 1,000
rows. Past 1,000, the table says how many are left and suggests a filter.
Done when: every Binance pair can be reached.

**A4. Prices from 1 upward always show 2 decimals (P1).** Every stablecoin
reads 1.00. Each exchange adapter will read the pair's tick size, and prices
use that many decimals, as on the exchange. Without a tick size we show five
significant digits from 1 up and four below 1.
Done when: USDC/USDT shows the exchange's own decimals (five on Binance, like
1.00054) and BTC/USDT still shows two.

**A5. "No coins match" right after a restart (P1).** For about 4 seconds
after the server starts, the table is empty and blames the filters. The
server will send the first table only once market data has arrived (or after
30 seconds), and until then the table says "Loading market data".

**A6. Offline looks the same as live (P1).** When the connection drops, only
the small status pill changes. A bar above the table will say when data
stopped and that we are reconnecting, and the rows and market strip are
dimmed until the stream is back.

**A7. Chart toolbar too wide (P1).** It wraps at 1440 px, and on a phone
about 630 px of buttons sit off screen. When space runs out, the least used
buttons move into a "More" menu, then labels shrink to icons. On phones the
timeframes become one menu button.
Done when: the toolbar fits on one row without sideways scrolling from
390 px to 1920 px.

**A8. Focus leaves open dialogs (P1).** Tab and Shift+Tab will cycle inside
the open dialog, and closing it returns focus to the button that opened it.

**A9. New indicator shows no values until the next tick (P2).** The legend
will update as soon as an indicator is added, even on a quiet coin or in
replay.

**A10. Full screen throws when refused (P2).** Catch the refusal and say
"Full screen is not available here".

**A11. Coin search order (P2).** "SOL" lists BNSOL and RESOLV before
SOL/USDT. Exact symbol matches will come first, then symbols that start with
the text, then the rest, busiest first in each group. Same order in the
chart's coin list and in the screener search.

**A12. Unknown pair page (P2).** Say the pair is not listed on that
exchange, and offer "Back to the screener" and the coin search. "Try again"
stays only for network errors.

**A13. Control characters in screen names (P2).** The server rejects them,
with the same rule as display names.

**A14. API errors in different formats (P2).** Every `/api` error becomes
JSON (`{"error": "..."}`): bad JSON, bad query strings, bodies that are too
large, wrong methods and unknown paths.

**A15. Missing site files (P1).** `robots.txt`, `favicon.ico` and
`manifest.webmanifest` return the app's HTML page. We ship real files and
app icons, and return 404 for missing files that have an extension. The
manifest is also what lets iPhone and iPad users add the app to the Home
Screen, which Web Push needs on those devices.

**A16. Old pages cached after a deploy (P1).** `index.html`, `sw.js` and the
manifest go out with `Cache-Control: no-cache`. Hashed files under `/assets`
are cached for a year.

**A17. 401 errors in the console when signed out (P2).** A new
`GET /api/v1/session` answers 200 with the user or `null`. The app calls it
at start instead of `/api/v1/me`, which keeps its 401 for API clients.

**A18. Light theme green below the contrast minimum (P2).** Darken the light
theme's up color to reach 4.5:1 on every light background, and check the
colorblind colors the same way.

**A19. Unnamed buttons on phones, no page heading (P2).** Icon-only buttons
keep an accessible name at every width. Each page gets one `h1` (visually
hidden on the screener).

**A20. Dead pairs and stablecoin clutter (P1).** Pairs with a zero price or
no volume in 24 hours are dropped. A new "Hide stablecoins and fiat" switch,
on by default, hides pairs whose base asset is a stablecoin, a fiat currency
or a gold token. The list lives in one place in `screeners-core`.

**A21. Confusing "USD" tab (P2).** Tabs become All, USDT, USDC, USD and
Watchlist. "USD" now means pairs quoted in USD only.

**A22. Startup timed out on Binance's pair list (P1).** Found while checking
A5. Binance's full spot pair list has grown to about 18 MB and took 21
seconds on our connection, past the 15-second request timeout, so the first
start attempt always failed and the table appeared after about 25 seconds.
We now ask only for trading pairs without permission sets (about 2.6 MB, 2
seconds) and give that one request 60 seconds. The table is ready about 8
seconds after the server starts.

## B. Unfinished items from the main PRD

**B1. Screener shortcuts and row density (P1, F1).** `?` opens the list of
screener shortcuts. A density switch (comfortable or compact) is saved with
the column layout.

**B2. Indicators on more timeframes (P0, section 7.3).** New columns: RSI 14
on 15m, 4h and 1d next to today's 1h column, and distance from the 50-day
and 200-day EMA. All can be filtered and sorted.
How: the 1h timeframe and 1-minute bars stay on live streams. 15m, 4h and
1d bars load over REST at start (200, 200 and 365 bars) and are refreshed
just after each bar closes, so no extra streams are needed; their live
values use the current price (ADR 0021).
Done when: for BTC, ETH and SOL each RSI column is within 1 point of the
chart's RSI 14 on the same timeframe.

**B3. One row per coin (P1, main PRD "merged multi-exchange rows").** A "One
row per coin" switch merges pairs that share a base asset, across quotes and
exchanges. The row shows the busiest pair's price and indicators, the 24h
volume of all its markets added up, the number of markets, and the gap
between the highest and lowest price.
Done when: TAO/USDT and TAO/USDC show as one TAO row with "2 markets", and
filters and sorting work on merged rows.

**B4. Alert options (P1, F9).** Each alert can fire once and then pause, or
fire every time (today's behavior, with its 15-minute wait). An optional end
date switches it off. Price-line alerts from the chart get the same choices.

**B5. Column groups (P2, F3).** The Columns menu groups columns into Price
and change, Volume, Momentum, Trend, Volatility, Market cap and Futures.
Each group can be shown or hidden at once.

## C. Market data features

**C1. Market cap and rank (P0).** Columns for market cap and rank, with
circulating supply on the chart page. From CoinGecko's top 1,000 coins,
refreshed every 10 minutes (5 calls). A pair is matched to a coin by symbol;
when several coins share one, the biggest market cap wins, and a short
override list fixes known mistakes. Works without an API key, and
`COINGECKO_API_KEY` takes a free demo key for higher limits.
Done when: BTC, ETH and SOL match CoinGecko's API and the table credits
CoinGecko. Filters take amounts like `10B` (K, M, B and T work in every
filter).

**C2. Price change over 1h, 4h, 7d and 30d (P0).** Columns next to today's
24h change, all filterable and sortable. Measured from our own candles: 1h
from 1-minute bars, 4h from 15-minute bars, 7d from 1-hour bars and 30d from
daily bars. Each is accurate to one bar of the timeframe it uses.
Done when: the values match a hand check against the chart's candles.

**C3. Global numbers (P1).** The market strip adds total crypto market cap
with its 24h change, BTC and ETH dominance (CoinGecko, every 10 minutes),
and the Crypto Fear & Greed Index with yesterday's value (alternative.me,
every hour). Each number links to its source.

**C4. RSI heatmap (P1).** A new page that places the top coins by their RSI
14 on a chosen timeframe (15m, 1h, 4h or 1d), over bands for oversold (below
30), weak, neutral, strong and overbought (above 70). Hover or tap shows a
coin's values, and a click opens its chart. Below it, a table lists RSI on
all four timeframes in colored cells, sortable by any of them.

**C5. Market heatmap (P1).** A new page with one tile per coin. Tile size is
market cap (or 24h volume); color is the price change over 1h, 4h, 24h, 7d
or 30d. Tiles show the symbol and the change, and a click opens the chart.
Usable on phones.

**C6. Markets for this coin (P1).** A chart page panel listing every market
we track for the coin: each exchange and quote, plus perpetual futures when
futures data is on. It shows price, 24h volume and the gap from the median
price.

**C7. Order book (P1).** A chart page panel with the top 20 bid and ask
levels, size bars, the spread and a small depth chart. Live from the
exchange's partial book stream, through the server. All viewers of a pair
share one upstream stream, which closes 30 seconds after the last viewer
leaves. Binance first; other exchanges say "not available yet".

**C8. Large trades (P1).** A chart page panel listing trades above a size
you pick (default $50,000), newest first, with side, price, size and time.
From Binance's aggregated trade stream, shared the same way as the order
book.

**C9. Futures data, read-only (P1).** A new Futures page with four tabs, and
screener columns:

- **Funding rates:** each coin's current or predicted funding rate on
  Binance, Bybit, OKX and Hyperliquid, with the funding interval and the
  next payment time. Screener column: average funding rate, shown as an 8h
  rate.
- **Open interest:** each coin's open interest in USD on each exchange, the
  total, and its change over 1h, 4h and 24h. Screener columns: open interest
  and its 24h change. Samples are stored, so the changes survive a restart.
- **Liquidations:** a live list (Binance, OKX, Bybit) and per-coin totals
  for 1h, 4h and 24h, split into longs and shorts.
- **Long/short ratio:** the share of accounts long versus short for the top
  30 coins (Binance, OKX, Bybit), every 5 minutes.

An exchange the server cannot reach shows as "not reachable" on the page.
Sources are in section 8.

**C10. Buy pressure (P2).** Columns "Buy share 1h" and "Buy share 24h": the
share of volume where the buyer took the ask, from Binance spot candles,
which report taker buy volume.

**C11. CSV export (P2).** "Download CSV" saves the loaded rows with the
columns on screen.

Found while building phase 3:

- At startup the 15m, 4h and 1d history loads queued ahead of the 1h and
  1-minute ones, so the main columns stayed empty for about 40 seconds
  after a restart. They now wait until every pair's main history is in:
  RSI 1h and the 1-hour change are back about 3 seconds after a restart.
- CoinGecko refused calls (HTTP 429) after several restarts in a row, and
  market cap stayed empty until it allowed them again. A 429 now waits at
  least a minute (or what `Retry-After` says), and the last good numbers
  are kept in the database, so a restart shows them at once.

## D. Performance and monitoring

**D1. Prometheus metrics (P1, main PRD section 8).** `/metrics` on its own
port (`METRICS_ADDR`) that Caddy does not expose: clients connected,
messages and bytes sent, snapshot build time, feed status, reconnects and
how far behind each feed runs.

**D2. Latency probe (P1, main PRD section 16).** The app measures
exchange-to-screen delay (p50 and p95), using a clock offset taken from the
server's pong, and shows it in the status tooltip. The server-side share is
also a metric. Only changes to rows the client already shows count, since a
row that just moved into view carries its last update time.

**D3. Smaller updates (P1).** Updates carry only the fields a client shows,
and only the ones that changed, instead of whole rows. This has to land
before the new columns roughly double the size of a row. Measured: a
typical update now carries about 6 values (208 bytes) instead of the whole
25-field row (about 520 bytes) (ADR 0020).

**D4. Load test (P1, main PRD section 8).** `tools/loadtest` opens many
WebSocket clients with the default screen and reports message rate, bytes,
and server CPU and memory. Run at 1,000 and 5,000 clients; results go in
`docs/perf.md`.

Result (2026-12-28, see docs/perf.md): 1,000 and 5,000 clients all stay
connected on one laptop. At 1,000 the server's own share of the delay is
about 40 ms; at 5,000 it grows to about 0.4 s. The p95 target of 500 ms from
exchange to screen is not met yet (about 1 s at 1,000 clients). The next
step is to compute each distinct screen's update once and share it between
clients.

## 8. Data sources

| Source | What we use | How often | Limits and our share | Terms | From the maintainer's network |
|---|---|---|---|---|---|
| Binance spot (`data-api` and `data-stream.binance.vision`) | Tickers, candles, order book, trades | Live | Already in use, under 50% | Public market data | Works |
| CoinGecko | Market cap, rank, supply, global numbers | 5 calls every 10 min | Keyless: limited per IP. Free demo key: 100 calls/min | Credit shown. The API terms page sits behind a bot check, so we worked from the docs (note 0006) | Works |
| alternative.me | Fear & Greed Index | 1 call an hour | 60 calls/min | Free, including commercial use; a credit is welcome | Works |
| Hyperliquid | Funding, open interest, mark price; predicted funding for Binance and Bybit | 2 calls a minute | 1,200 weight/min per IP; we use about 40 | Public API documented for developers | Works |
| OKX | Funding, open interest, liquidations, long/short | Every minute; liquidations live | Under 50% of published limits | Public market data | Works since 2026-12-28; checked by CI |
| Binance USDⓈ-M futures | Funding, open interest, liquidations, long/short | Every minute; liquidations live | Under 50% | Public market data | Works since 2026-12-28; refuses US CI runners |
| Bybit | Funding, open interest, liquidations, long/short | Every minute; liquidations live | Under 50% | Public market data | Works since 2026-12-28; refuses US CI runners |

The futures adapters were written from the exchanges' published docs and
tested against saved examples. On 2026-12-28 the local network stopped
blocking Binance futures, OKX and Bybit (nothing in this project changed;
the hosts simply resolved again), so funding, open interest and long/short
were then checked live on all four exchanges. The OKX liquidation stream
delivered liquidations while watched; the Binance and Bybit streams
connected and accepted the subscription, but the market was quiet, so the
page marks those two "liquidations not checked live".

## 9. How we test

- Rust: unit tests for every new formula (multi-period change, 4h bars,
  merged rows, open interest change) and for each parser, against saved
  examples of each API.
- Web: Vitest for formatting, search order, the treemap layout and CSV
  output.
- Browser: the QA scripts from 2026-12-27 rerun at the end of each phase in
  headless Chrome (desktop and phone widths, both themes), plus new checks
  for each feature.
- Live: Binance spot, CoinGecko, alternative.me and Hyperliquid from the
  local stack; OKX through the `live-exchanges` workflow.
- Every PR: `make fmt lint test`, `cargo deny` and CodeQL.

## 10. Phases

| Phase | Items | Pull requests |
|---|---|---|
| 1. Fixes | A1 to A22 | #22 |
| 2. Screener columns | B2, C2, C10, D3, B5 | #23 |
| 3. Coins and the market | C1, C3, C4, C5, B3, C11, B1 | #24 |
| 4. Chart panels | C6, C7, C8 | #25 |
| 5. Futures | C9 | #26 |
| 6. Alerts and operations | B4, D1, D2, D4 | #27 |

Each phase ends with the browser QA run and a merged PR with CI green.

## 11. Not in this release

| Item | Why not now |
|---|---|
| Chart additions from the QA report (more chart types, indicators and drawing tools; layout sync) | Planned for the next round, so this one stays reviewable |
| Custom periods per column, like RSI 7 | The server computes every column for every pair; fixed common settings keep that cheap |
| 5m indicator columns | Too noisy for a screener; 15m is the shortest |
| ETF flows | No free source with clear terms |
| Options data | The main source (Deribit) is blocked on our network, so we could not check it |
| Exchange reserves | Only paid on-chain data providers have them |
| Liquidation heatmap | It is an estimate built from leverage guesses we cannot check; we show actual liquidations instead |
| WASM filter previews | Low value for the effort |
| Bybit spot live check | Needs a CI runner outside the US |

## 12. Risks

| Risk | What we do |
|---|---|
| Futures adapters we cannot run here break on real data | Built from published docs, tested against saved examples, OKX checked in CI, a clear "not checked live" label |
| CoinGecko's keyless limit is shared by everyone on the same IP | 5 calls per 10 minutes, back off on 429, optional free key |
| Wrong market cap for coins that share a symbol | Biggest coin wins, an override list, top 1,000 coins only |
| Startup gets slower with more candle history | Measure it. Target: table ready within 30 seconds of start |
| Rows grow with the new columns | D3 sends only shown and changed fields |
| A third-party API changes or closes | Each source is optional; the table works without it and says what is missing |
