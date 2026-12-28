# Screeners: Product Requirements

| | |
|---|---|
| Status | v0.3 shipped: passkey accounts, sync, alerts, column layout and candle storage; OKX, Bybit, Kraken and Coinbase adapters built (off by default). 0.4 in progress: [PRD-0.4.md](PRD-0.4.md) |
| Owner | @nadillananda |
| Last updated | 2026-12-27 |
| License | MPL-2.0 (ADR 0013) |

## 1. Summary

Screeners is an open-source, self-hostable crypto screener. It shows a live
table of coins, lets you filter and sort them by price action and technical
indicators, and keeps the numbers moving in real time without a page refresh.

Any coin opens in a full chart with indicators and drawing tools, so people
can check a setup without leaving for another app.

Screeners is independent. Its features are the ones common across trading
software, built from public definitions. We first planned to model it on
TradingView's screener, but TradingView's terms forbid using its service to
build a competing product, so we do not study or copy it (research note
0001, ADR 0006). We use [REA](https://github.com/morluto/rea) on our own app,
and look at other sites only as ordinary visitors when their terms allow it.
Market data comes straight from public exchange APIs.

## 2. Why build this

- Good screeners are mostly closed and paid. Free tiers limit columns, refresh
  rates and the number of saved screens.
- Traders who want to run a screener on their own machine, or change how an
  indicator is calculated, have few options.
- Most open-source projects in this space are scripts or notebooks. There is
  no maintained app with a fast UI, live data and a clean codebase that people
  can extend.

## 3. Goals and non-goals

### Goals

1. A screener table that updates live for 1,000+ spot pairs with no visible
   lag or jank.
2. Filters on price, change, volume and common indicators (RSI, EMA, ATR,
   relative volume), combined with AND logic in v1.
3. Saved screens that can be shared with a link.
4. One-command local setup (`docker compose up`) and a codebase that a new
   contributor can find their way around in an afternoon.
5. A written, repeatable research process with REA, so feature work is based
   on observed behavior rather than guesswork.

### Non-goals (for 1.0)

- Order placement, exchange API keys or anything that touches user funds.
- Stocks and forex. Futures appear only as read-only market data
  (funding, open interest, liquidations) from 0.4 on (ADR 0019).
- Pine Script or any other scripting language. The chart has a large set
  of built-in indicators and drawing tools instead (F6).
- Social features (ideas, comments, follows).
- Mobile native apps. The web app must work well on phones, which is enough.

## 4. Who it is for

| Persona | What they want | What they care about most |
|---|---|---|
| Active trader | Spot coins breaking out or getting oversold, right now | Speed, accurate numbers, keyboard use |
| Hobby quant | Change indicator settings, add new columns, run it at home | Readable code, clear extension points |
| Self-hoster | Run a private instance for a small group | Easy deploy, low memory, no tracking |
| Contributor | Pick up an issue and ship a fix | Docs, tests, a predictable layout |

## 5. Research with REA (clean-room process)

REA lets a coding agent look at how software works and return evidence:
page structure, scripts, network requests and the limits of what it saw. We
use it in a two-step process so that what we learn turns into a spec, and
only the spec reaches the code.

> **Outcome of the first round (2026-12-23).** The terms check came first,
> and TradingView's terms rule out studying it (note 0001, ADR 0006). The
> questions in 5.2 were therefore answered from general practice, from
> ordinary visits to CoinGlass within its terms (note 0002), from the
> original indicator definitions (note 0003), and by measuring our own app
> with REA (note 0004). The process below stays for software whose terms
> allow it.

### 5.1 Ground rules

- Read the target's terms of use before any session. If a step below is not
  allowed by those terms, skip it. If the terms forbid building a competing
  product from it, do not study it at all (TradingView is in that group).
- Follow REA's [DISCLAIMER](https://github.com/morluto/rea/blob/main/DISCLAIMER.md).
  No bypassing logins, paywalls, bot protection or rate limits.
- Only observe pages you can open yourself in your own browser.
- Never commit raw captures, HAR files, script sources or screenshots of
  other products to this repository. They stay on the researcher's machine.
- The output of research is a behavior note written in plain words, saved in
  `docs/research/notes/`. Notes describe general patterns, not how another
  product's code works.
- People who write a research note do not also implement that feature in the
  same pull request. A second person builds from the note.
- The product never calls another product's private endpoints, loads its
  scripts or reuses its data.

### 5.2 What we want to learn

| Question | REA surface | Output |
|---|---|---|
| Which columns and filter types does the screener offer, and how are they grouped? | `inspect_web_page` (DOM and accessibility tree) | Column and filter catalog |
| How do filter controls behave (ranges, presets, "above/below", "crosses")? | `observe_web_session` while using the filters | Filter semantics table |
| How often does the table refresh, and does it send full tables or changes? | `inspect_web_page` (WebSocket frame sizes and timing), `inspect_web_network_capture` on a HAR you recorded | Update cadence and payload-size notes |
| How does the table stay smooth with thousands of rows? | `inspect_web_page` (DOM node counts while scrolling) | Rendering notes (virtualization, batching) |
| What happens on reconnect, tab sleep and slow networks? | `observe_web_session` with DevTools network throttling | Resilience requirements |
| How are saved screens and shared links structured from the user's point of view? | `observe_web_session` | URL and sharing requirements |

### 5.3 Workflow

1. Set up REA: `npx rea-agents setup` (see the REA setup guide).
2. Start a Chrome-family browser with remote debugging on a port you choose,
   log in with your own account and open the screener page.
3. Ask your agent to run the session through REA, for example
   `list_browser_targets`, then `inspect_web_page` with `detail: "summary"`.
4. Record a HAR from DevTools if you need timing data, then run
   `rea inspect-web-network-capture /abs/path/session.har har --json`.
5. Write the note from `docs/research/TEMPLATE.md`. Cite which REA tool gave
   each finding, mark anything unconfirmed, and delete local captures when the
   note is merged.

The full playbook lives in [docs/research/README.md](research/README.md).

## 6. Features

Priorities: **P0** must ship in the MVP, **P1** ships in 1.0, **P2** after 1.0.

### F1. Live screener table (P0)

- Shows one row per trading pair with these default columns: symbol, last
  price, 24h change %, 24h quote volume, RSI(14), EMA(20) distance %, and
  relative volume.
- Values update in place at most 4 times per second per row. Price cells
  flash green or red for 600 ms on change.
- Sort by any column, ascending or descending. Sort survives live updates
  without rows jumping under the cursor while the user hovers the table.
- Handles 2,000 rows at 60 fps on a mid-range laptop using row
  virtualization.
- Empty, loading, stale and error states are all designed, not left blank.
  If an exchange feed drops, its rows stay on screen with their last values
  and are marked stale until the feed reconnects. A quiet coin with no recent
  trades is not stale.

### F2. Filters (P0)

- Filter by any numeric column with `>`, `>=`, `<`, `<=` and `between`.
- Filter by exchange and quote asset (USDT, USDC, BTC, ...).
- Up to 20 conditions per screen, joined with AND.
- Filters run on the server so a phone does not need to receive every row.
- Changing a filter updates the table in under 200 ms on a normal connection.

### F3. Columns (P1)

Status: shipped, except per-column indicator settings and column groups.
Columns can be hidden, moved (drag a header, or Alt + arrow keys in the
Columns menu) and resized (drag a header's edge, or arrow keys on it). The
layout is kept in the browser, synced to the account when signed in, and
saved with a shared screen.

- Pick, reorder and resize columns. Layout is saved with the screen.
- Indicator settings are part of the column (for example RSI length 14 or 7,
  timeframe 1h or 4h).
- Column groups: Price, Volume, Momentum, Trend, Volatility.

### F4. Preset screens (P0)

Ship at least five presets so a first-time user sees something useful:
Top gainers, Top losers, Volume spike (relative volume > 3), Oversold
(RSI < 30) and Overbought (RSI > 70).

### F5. Saved and shared screens (P1)

Status: shipped. The Share button saves the screen, with its column layout,
and copies a `?s=<slug>` link; opening it shows the screen with a "Shared"
tag. Screens saved while signed in are listed under "My screens", where they
can be opened, copied or deleted.

- Save a screen (filters, sort, columns) with a name.
- Every saved screen gets a short link. Opening the link shows the same
  screen, read-only, even without an account.
- Anonymous users can keep screens in the browser. Signing in moves them to
  the server.

### F6. Coin chart (P1)

Status: shipped. Built on Lightweight Charts with our own drawing layer
(ADR 0007). Requirements from research notes 0003 and 0005.

- Clicking a row, pressing Enter on it, or a summary-strip link opens a
  full chart page at `?chart=<pair>&tf=<interval>`. Back returns to the
  screener. A side list shows the current screen and finds any pair.
- Header: live price, 24h change, volume, RSI, watchlist star, and a "feed
  paused" tag when the exchange feed is down.
- Timeframes 1m, 5m, 15m, 30m, 1h, 4h, 1D, 1W. Chart types: candles,
  hollow candles, OHLC bars, Heikin Ashi, line, line with markers, step
  line, area, baseline, columns. Scales: linear, log, percent, indexed to
  100, and flipped.
- Indicators with settings, visibility and removal from the legend
  (research notes 0003 and 0005). Price pane: volume, SMA, EMA, WMA, Hull
  MA, VWMA, Bollinger Bands, Keltner, Donchian, VWAP, Parabolic SAR,
  SuperTrend, pivot points, volume profile of the visible range. Own
  panes: RSI, Stochastic RSI, MACD, Stochastic, ADX/DMI, Aroon, ATR, OBV,
  MFI, Chaikin Money Flow, CCI, Williams %R, rate of change. Defaults:
  volume, EMA 20, EMA 50.
- Drawing tools, grouped in fly-out menus: trend line, ray, extended line,
  arrow, horizontal line, horizontal ray, vertical line, cross line,
  parallel channel, regression channel, pitchfork, rectangle, ellipse,
  triangle, Fibonacci retracement and extension, measure, long and short
  position, anchored VWAP, text note, price label.
- Drawing workflow: click-click or press-drag-release to place, magnet
  snapping to OHLC, select, move and resize with handles, color and width,
  duplicate, lock one or all, hide one or all, a list of every drawing,
  remove all, undo and redo. Drawings are stored per coin as (bar time,
  price) and appear on every timeframe.
- A horizontal line, cross line or price label can become a price alert
  (F9) with one click.
- Replay: pick a past bar, then step or play forward at 1 to 10 bars a
  second; leaving it returns to the live chart.
- Display settings: time zone (local or UTC), grid, crosshair snapping,
  last price line, countdown to the bar close, symbol watermark.
- Compare: up to three coins drawn over the chart, with the scale in
  percent while they are shown.
- Layouts: one chart, two side by side, two stacked, or four. The other
  charts follow the main coin on their own timeframes, or show any coin;
  their crosshairs follow the main chart, and any of them can be swapped
  in as the main chart. Phones show the main chart only.
- Live candles while the chart is open; older history loads on scroll; gaps
  reload after a reconnect. The chart can be saved as a PNG and shown full
  screen.
- Keyboard: Esc cancels or deselects, Delete removes, Ctrl or Cmd+Z undoes,
  Shift+Ctrl or Cmd+Z redoes, Ctrl or Cmd+D duplicates, twelve letter keys
  pick tools, Shift+R starts a replay (Space plays, arrows step), `?` lists
  every shortcut. Arrow keys move between table rows.
- Not yet: bar-count chart types such as Renko, and Ichimoku (note 0005).

### F7. Watchlists (P1)

Status: shipped. Kept in the browser, and synced to the account when
signed in (ADR 0008, ADR 0010).

- Star a coin to add it to a watchlist. A watchlist can be used as a filter.

### F8. Accounts (P1)

Status: shipped. Passkeys (ADR 0010), with email sign-in as a fallback
(ADR 0017): a signed-in user can add a confirmed address, then sign in with
a one-time link or code when their passkeys are not at hand. New accounts
still start with a passkey. Email is off unless the server has `SMTP_URL`.

- Sign in with a passkey (WebAuthn). Email magic link as a fallback.
- No passwords stored. The app works fully without an account.
- Watchlist, column layout, chart settings and drawings sync while signed in.
- Manage passkeys, sign out on all devices, delete the account and its data.

### F9. Alerts (P2)

Status: shipped (ADR 0011, ADR 0015): server-side checks, live in-page
alerts, Web Push to every browser the user turned it on in (even with no
tab open), and signed webhooks. Push can be turned off per alert.

- Notify when a coin enters or leaves a screen. Delivery by browser push and
  webhook. Evaluated on the server.

### F10. Multiple exchanges (P1 / P2)

Status: OKX, Bybit, Kraken and Coinbase spot adapters are built on one
shared design (ADR 0009) and tested against recorded messages. Coinbase has
no candle stream, so its live candles are built from trades (ADR 0014).
OKX and Kraken passed the live check against the real exchanges on
2026-12-23, Coinbase on 2026-12-26. Bybit refuses requests from US
addresses, where GitHub's runners are, so it has only been checked against
recorded messages so far. All four are off by default, since each adds
several hundred pairs and its own connections and some regions block some
exchanges; turn them on with `EXCHANGES`. Rows show their exchange, and the
screener can filter by exchange.

- MVP: Binance spot.
- 1.0: add Coinbase Exchange, Kraken, OKX and Bybit spot through the same
  adapter interface.
- A coin listed on several exchanges shows one row per exchange in 1.0. A
  merged view is P2.

## 7. Market data

### 7.1 Sources

| Source | Use | Transport |
|---|---|---|
| Binance spot | Default feed: 24h mini tickers for all pairs, klines for the top N pairs by volume | WebSocket, REST for backfill |
| OKX, Bybit, Kraken spot | Built, off by default (`EXCHANGES`) | WebSocket, REST for backfill; Bybit tickers by REST polling |
| Coinbase Exchange spot | Built, off by default (`EXCHANGES`); live candles built from trades (ADR 0014) | WebSocket tickers and trades, REST for backfill |
| CoinGecko (free tier) | Market cap, rank and global numbers, refreshed every 10 minutes (ADR 0018) | REST |
| alternative.me | Crypto Fear & Greed Index, hourly (ADR 0018) | REST |
| Hyperliquid, Binance USDⓈ-M, OKX, Bybit futures | Read-only funding, open interest, liquidations, long/short (ADR 0019) | REST, WebSocket for liquidations |

Only public, unauthenticated endpoints. Each adapter must document the
exchange's published rate limits and stay under 50% of them. For Binance we
default to its market-data-only hosts (`data-api.binance.vision` and
`data-stream.binance.vision`), since market data is all we need.

### 7.2 Metrics

| Metric | Definition |
|---|---|
| Last price | Latest close from the exchange's ticker stream |
| 24h change % | `(last - open_24h) / open_24h * 100` |
| 24h quote volume | Sum of quote-asset volume over the rolling 24h window, as reported by the exchange |
| RSI(n) | Wilder's RSI on closed bars, plus a live value from the open bar |
| EMA(n) distance % | `(last - EMA(n)) / EMA(n) * 100` |
| ATR(n) % | Wilder's ATR as a percentage of last price |
| Relative volume | Current bar volume / average volume of the previous 20 bars |
| Change over 1h, 4h, 7d, 30d % | `(last - close) / close * 100`, where `close` is the newest bar that closed at least that long ago: 1m bars for 1h, 15m for 4h, 1h for 7d, 1d for 30d. Accurate to one bar; empty when the bars do not reach back that far |
| RSI 14 on 15m, 4h, 1d | Wilder's RSI on closed bars of that timeframe, with the live price as the close of the open bar |
| EMA 50d and 200d distance % | Distance from the 50- and 200-bar EMA of daily closes |
| Buy share % | Taker buy volume / volume, over the last hour (1m bars) or 24 hours (1h bars). Binance only, since other exchanges do not report taker volume in candles |

Indicator math lives in one Rust crate with unit tests against known values.
Every formula is documented next to the code.

### 7.3 Timeframes

The main indicators (RSI, EMA, ATR, relative volume) use one configurable
timeframe (default 1h), followed live. Since 0.4, RSI 14 also comes on 15m,
4h and 1d, and the change columns use 1m, 15m and 1d bars. Those extra
timeframes are loaded over REST and refreshed after each bar closes, so they
cost no extra streams (ADR 0021). 5m is left out as too noisy for a screener.

## 8. Non-functional requirements

| Area | Requirement |
|---|---|
| Latency | Exchange event to pixel: p95 under 500 ms on a normal connection |
| Throughput | One server node handles 5,000 concurrent WebSocket clients with 2,000 symbols |
| Memory | Server stays under 512 MB RSS with 2,000 symbols and 500 bars of history each |
| Payload | Initial screen under 150 KB compressed for 500 rows. Updates are binary (MessagePack) |
| Availability | Feed adapters reconnect with backoff and jitter. A dead feed marks its rows stale instead of dropping them |
| Accessibility | WCAG 2.2 AA. Full keyboard use. Up/down colors have a colorblind-safe option and never rely on color alone |
| Browser support | Last two versions of Chrome, Edge, Firefox and Safari |
| Privacy | No third-party trackers, no analytics by default. Self-hosters can add their own |
| Observability | Structured JSON logs, Prometheus metrics, health and readiness endpoints |

## 9. Technology choices

Each choice below has an Architecture Decision Record in `docs/adr/`.

| Area | Choice | Why |
|---|---|---|
| Backend and market engine | **Rust** (Tokio, Axum) | No garbage collector pauses during bursts of market data, memory safety without a runtime cost, and very low memory per WebSocket connection |
| Shared library (indicators, filters, protocol types) | **Rust crate** `screeners-core`, no I/O | One source of truth for math and message types. Can be compiled to WebAssembly later for in-browser previews |
| Hot data ("memory") | **In-process state** owned by one engine task, published as immutable snapshots through a Tokio `watch` channel | Readers never block the writer, and a snapshot is a single pointer swap. No external cache in the hot path |
| Shared cache and fan-out | **Valkey** (open-source Redis fork), not used yet | Rate-limit counters and pub/sub between server nodes once we run more than one. Sessions live in PostgreSQL (ADR 0010) |
| Storage | **PostgreSQL 17 + TimescaleDB** | One database for users, saved screens and candle history. Hypertables and compression keep years of candles cheap to store |
| Real-time transport | **WebSocket** with **MessagePack** frames | Binary, compact, no code generation step, good libraries in Rust and TypeScript |
| Frontend | **TypeScript + React + Vite** | Large contributor pool, strong typing, fast dev server |
| Table | **TanStack Table + TanStack Virtual** | Headless, so we own the markup and styles. Virtualization keeps 2,000 rows smooth |
| Client state | **Zustand** | Small, predictable, easy to subscribe to slices so a price tick re-renders one cell, not the page |
| Stream decoding | **Web Worker** | MessagePack decoding and row merging happen off the main thread |
| Charts (F6) | **Lightweight Charts** (Apache-2.0) | Small canvas library. We keep its attribution notice as its license requires |
| Styling | **CSS Modules + CSS custom properties** | No runtime cost, design tokens in one file, dark and light themes |
| Chart drawings and indicators | **Own drawing layer** (one series primitive) and **TypeScript indicator math** tested against the Rust reference values | Full control over tools and behavior; chart and table agree |
| Auth | **Passkeys (webauthn-rs, MPL-2.0)**, sessions in `HttpOnly` cookies | No passwords to leak, nothing secret stored on the server |
| Reverse proxy and TLS | **Caddy** | Automatic HTTPS, HTTP/2 and HTTP/3, small config |
| Packaging | **Docker** multi-stage builds, distroless runtime images | Small images with no shell or package manager |
| CI | **GitHub Actions** | Lint, test, build, `cargo deny`, CodeQL and Dependabot |

## 10. Architecture

```
 Exchanges (public WS/REST)
   │
   ▼
 screeners-feeds ── MarketEvent ──► screeners-engine ── Arc<Snapshot> (watch) ──┐
   one runner, an adapter            one task owns state,                        │
   per exchange, shared              updates indicators,                         ▼
   candle hub, backoff               publishes every 250 ms          screeners-server (Axum)
                                     closed 1m candles ──┐           ├─ /ws  one task per client,
                                                         ▼           │        diffs shared per screen,
 PostgreSQL + TimescaleDB ◄─── screeners-store ◄─── candle writer    │        push the user's alerts
   users, passkeys, sessions,     sqlx, migrations ◄─────────────────┤─ /api/v1  REST: screens, candles,
   screens, synced data,                                             │           auth, account, alerts
   alerts, candles                                                   ├─ alert engine (every 5 s)
                                                                     └─ /healthz, /readyz
 Valkey (planned: multi-node pub/sub) ◄───────────────────────────────┘
                                                                              │ MessagePack over WSS
                                                                              ▼
                                                    web/ (React)  ◄── Web Worker decodes + merges rows
```

Details, crate boundaries and the folder layout are in
[architecture.md](architecture.md).

## 11. API surface (v1)

### REST

| Method | Path | Purpose |
|---|---|---|
| GET | `/healthz` | Liveness |
| GET | `/readyz` | Feeds connected and database reachable |
| GET | `/api/v1/symbols` | All tracked pairs with exchange and quote asset |
| GET | `/api/v1/coins/{base}` | A coin's market cap, rank and supply (CoinGecko), and every tracked pair of it |
| GET | `/api/v1/futures` | Funding, open interest, long/short and recent liquidations on each futures exchange, per-coin totals, and how each source is doing |
| GET | `/api/v1/futures/open-interest/{base}?days=7` | One coin's open interest over 1 to 30 days, added up over exchanges, every 5 minutes |
| GET | `/api/v1/presets` | Built-in screens |
| GET | `/api/v1/candles?pair=&interval=&limit=&end=` | Chart history, newest page cached for 3 s, older pages for 10 min |
| POST | `/api/v1/screens` | Save a screen, returns it with its share `slug` |
| GET | `/api/v1/screens/{slug}` | Load a saved screen |
| POST | `/api/v1/auth/register/start`, `/finish` | Create an account with a passkey |
| POST | `/api/v1/auth/login/start`, `/finish` | Sign in with a passkey |
| POST | `/api/v1/auth/logout` | End this session |
| GET | `/api/v1/auth/methods` | Which sign-in methods this server offers |
| POST | `/api/v1/auth/email/start`, `/finish` | Email a sign-in link, then sign in with its token or code |
| POST, DELETE | `/api/v1/me/email`, `POST /api/v1/me/email/verify` | Add an address for email sign-in (after its code comes back), or remove it |
| GET | `/api/v1/session` | The signed-in user, or `null` when signed out (never 401); 503 when accounts are off |
| GET, PATCH, DELETE | `/api/v1/me` | The account: read, rename, delete with all its data |
| POST | `/api/v1/me/sign-out-everywhere` | End every session |
| POST, DELETE | `/api/v1/me/passkeys/start`, `/finish`, `/{id}` | Add or remove a passkey (never the last one) |
| GET, PUT, DELETE | `/api/v1/me/data/{key}`, `GET /api/v1/me/data?prefix=` | Synced documents: watchlist, layout, chart settings, drawings |
| GET, DELETE | `/api/v1/me/screens`, `/{slug}` | The user's saved screens |
| GET, POST, PATCH, DELETE | `/api/v1/me/alerts`, `/{id}` | Alerts and their webhooks |
| GET | `/api/v1/me/alerts/events?limit=` | What alerts fired, newest first |
| GET | `/api/v1/push/key` | The server's VAPID public key, for subscribing |
| GET, POST, DELETE | `/api/v1/me/push`, `DELETE /api/v1/me/push/{id}` | Browsers with push on: list, add this one, remove |
| POST | `/api/v1/me/push/test` | Send a test notification to every browser of the user |

Writes need a matching `Origin` header (see section 12). Sign-up and
sign-in have their own stricter per-IP limit. Every error answer is JSON:
`{"error": {"code": "...", "message": "..."}}`.

### WebSocket `/ws`

Binary MessagePack frames. JSON text frames are accepted in development
builds for debugging.

Client to server: `subscribe { screen }`, `unsubscribe`,
`watch_candles { pair_id, interval }`, `watch_candles_set { streams }` (up
to 8 feeds at once, for layouts and compare lines), `unwatch_candles`,
`watch_depth { pair_id, book, trades, min_quote }` (one pair's order book
and large trades, Binance only for now),
`ping`. A screen
can include watchlist `ids`, a `search` text and the `columns` on screen,
so rows carry only those fields.

Server to client: `snapshot { seq, total, rows }` on subscribe,
`delta { seq, total, order?, upserts, removed }` after that (rows are
patches: only the columns asked for, and in a delta only what changed),
`candle { pair_id, interval, candle, closed }` and `pair_row { row }` for
the open chart, `resync_candles` after an upstream gap,
`summary { summary }` on connect and at most every 2 s,
`book { pair_id, book }` and `trades { pair_id, trades }` at most four
times a second for the watched pair,
`alert { alert }` for the signed-in user's alerts,
`error { code, message }` and `pong { now }` (the server's clock in Unix
milliseconds, which the client uses to measure delay from the exchange).

Every message type is defined once in `screeners-core::protocol` and the
TypeScript types are generated from it with `ts-rs`.

## 12. Security and privacy

- **Transport**: HTTPS only in production, HSTS, TLS handled by Caddy.
- **Headers**: strict Content-Security-Policy (no inline scripts, no
  third-party origins), `X-Content-Type-Options`, `Referrer-Policy`,
  `Permissions-Policy`, `frame-ancestors 'none'`.
- **WebSocket**: `Origin` checked against an allow list on upgrade, 16 KB max
  inbound message, idle timeout, a cap on connections per IP.
- **Input**: every request body has a size limit and is validated against
  typed structs. A screen is capped at 20 conditions and 500 rows of output so
  one client cannot make the server do unbounded work.
- **Rate limits**: per-IP limits on REST and on WebSocket subscribe messages.
- **Auth**: passkeys with user verification, `HttpOnly; Secure;
  SameSite=Lax` session cookies, only a SHA-256 hash of each
  session token stored. Every state-changing request must carry a matching
  `Origin`; a request with the session cookie and no `Origin` is refused.
- **Web Push**: messages encrypted per browser (RFC 8291) and signed with
  the server's VAPID key (RFC 8292). Push service URLs get the same address
  checks as webhooks. Subscriptions belong to a sign-in session and end
  with it (ADR 0015).
- **Webhooks**: https only, every resolved address must be public, the
  connection is pinned to the checked address, no redirects, short
  timeouts, signed with a per-alert secret (ADR 0011).
- **Email sign-in**: one-time links and codes, 15 minutes, hashed at rest,
  five wrong codes per token, three emails per address per 15 minutes, the
  same answer whether or not an address has an account, links built from
  `PUBLIC_URL` only (ADR 0017).
- **Data**: we store no exchange keys and no payment data. User records hold a
  display name, passkey public keys and, only if the user adds one, a
  confirmed email address used for signing in.
- **Supply chain**: `cargo deny` (licenses, advisories, duplicate crates),
  `pnpm audit`, Dependabot (Cargo, npm, Docker and GitHub Actions), CodeQL,
  lockfiles committed.
- **Runtime**: containers run as a non-root user on distroless images with a
  read-only root filesystem.
- **Disclosure**: see [SECURITY.md](../SECURITY.md).

## 13. Storage and retention

| Data | Store | Retention |
|---|---|---|
| Live state (tickers, open bars, indicators) | Engine memory | Rebuilt on start from backfill |
| 1m candles | TimescaleDB hypertable | 30 days, compressed after 2 days |
| 1h and 1d candles | Continuous aggregates | Kept indefinitely |
| Users, passkeys, screens, synced settings, alerts | PostgreSQL | Until the user deletes them |
| Sessions | PostgreSQL | 30 days from last use, a year at most; expired rows removed hourly |
| Push subscriptions | PostgreSQL | Until the session that made them ends, or the push service drops them |
| Alert events | PostgreSQL | 30 days |
| Rate-limit counters | Server memory (Valkey once there are several nodes) | One minute windows |

Backups: daily `pg_dump` in the reference deployment, documented in
`infra/README.md`.

## 14. UX principles

- Dense by default. Traders want many rows on screen. A comfortable density
  toggle is available.
- Numbers use tabular figures and right alignment so columns line up.
- Dark theme first, light theme supported, both from the same tokens.
- Nothing moves unless the data changed. No decorative animation.
- Every action has a keyboard path. `/` focuses the filter bar, `?` shows
  shortcuts.
- Layout works from 360 px wide. On phones the table pins the symbol column
  and scrolls the rest sideways.

## 15. Milestones

| Milestone | Scope | Exit criteria |
|---|---|---|
| M0 Research | Terms check and research notes | Done: notes 0001 to 0004 |
| M1 Data pipeline | Binance adapter, engine, indicators, `/ws` snapshots | Done |
| M2 Screener UI (MVP) | F1, F2, F4, summary strip, search, tabs | Done |
| M3 Persistence | Postgres, saved screens, share links, columns (F3, F5), candle storage | Done |
| M4 Accounts and chart | Chart (F6), watchlists (F7), passkeys and sync (F8), alerts (F9) | Done: passkey, sync and alert flows tested end to end in a browser |
| M5 1.0 | More exchanges (OKX, Kraken and Coinbase pass the live check, Bybit needs a non-US runner), multi-timeframe, hardening | Live check green for each exchange, load test at 5,000 clients, docs complete |
| M6 0.4 | QA fixes, multi-timeframe columns, market cap, heatmaps, order book, futures data ([PRD-0.4.md](PRD-0.4.md)) | Every P0 item done; QA scripts pass |
| Later | WASM previews | |

## 16. How we measure success

- Time from `git clone` to a running local app: under 10 minutes.
- p95 exchange-to-pixel latency under 500 ms, measured by a built-in probe.
- Server memory under 512 MB at 2,000 symbols.
- 25 outside contributors with merged PRs within six months of 1.0.
- Zero high-severity security issues open longer than 14 days.

## 17. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Research drifts into copying | Legal trouble, project takedown | Terms check before any research, clean-room rules in section 5, no raw captures in git; TradingView excluded (ADR 0006) |
| Exchange rate limits or IP bans | Missing data | Stay under 50% of published limits, one shared connection per stream, backoff with jitter |
| Exchange API changes | Broken feed | Adapter contract tests with recorded fixtures, stale-row display instead of silent gaps |
| Indicator values differ from other platforms | Users lose trust | Document every formula, test against reference values, show the settings used in the column header |
| UI slows down with many rows | Bad first impression | Virtualization, worker decoding, batched updates, a performance budget checked in CI |
| Single maintainer | Project stalls | Clear docs, good-first-issue labels, small crates with obvious owners |

## 18. Open questions

1. Should the MVP include a hosted public demo, and who pays for it?
2. Do we merge the same coin across exchanges by default in 1.0, or keep one
   row per exchange? *Answered in 0.4: one row per pair by default, with a
   "One row per coin" switch (PRD-0.4 B3).*
3. Is CoinGecko's free tier enough for market cap, or do we skip market cap
   until 1.0? *Answered: it is (ADR 0018).*
4. Do we want a WASM build of `screeners-core` in 1.0 so filters can preview
   offline?

## 19. Legal note

Screeners is an independent project. It is not affiliated with, endorsed by
or connected to TradingView, Inc. or any other trading platform. Names of
other products appear only to record facts, such as whose terms we checked.
See [DISCLAIMER.md](../DISCLAIMER.md).
