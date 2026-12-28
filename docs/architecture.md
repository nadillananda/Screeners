# Architecture

This page explains how the pieces fit together and where new code should go.
Read the [PRD](PRD.md) first for the why.

## Folder layout

```
screeners/
├── crates/                    Rust workspace
│   ├── core/                  screeners-core: types, indicators, screen logic, wire protocol. No I/O.
│   ├── feeds/                 screeners-feeds: shared spot runner, one adapter per exchange, live candle hub
│   ├── engine/                screeners-engine: owns live market state, publishes snapshots, builds per-client views
│   ├── store/                 screeners-store: PostgreSQL access and SQL migrations
│   └── server/                screeners-server: the binary. HTTP, WebSocket, passkeys, alerts, candle cache and writer
├── web/                       React + TypeScript client
│   └── src/
│       ├── app/               App shell and layout
│       ├── components/        Logo, icons, menu, dialog, shared button styles
│       ├── features/screener/ Table, column layout, controls, summary strip, store
│       ├── features/chart/    Chart page, controller, indicators, drawing tools, sync
│       ├── features/account/  Sign-in, account settings, my screens, sync of watchlist and columns
│       ├── features/alerts/   Bell, alerts panel, create dialog, live alert feed
│       ├── lib/               API client, passkeys, stream client, router, theme, storage, toast, generated protocol types
│       ├── workers/           Web Worker that owns the WebSocket
│       └── styles/            Design tokens and global CSS
├── infra/
│   ├── docker/                Dockerfiles for server and web
│   └── caddy/                 Reverse proxy and security headers
├── docs/
│   ├── PRD.md                 Product requirements
│   ├── architecture.md        This file
│   ├── adr/                   Architecture decision records
│   ├── research/              REA playbook and research notes
│   └── assets/brand/          Logo files and brand guide
├── scripts/brand/             Logo build script
├── compose.yaml               Local and single-node deployment
└── Makefile                   Common tasks
```

## Crate rules

Dependencies point one way only:

```
server ──► engine ──► core
   │                   ▲
   ├──► feeds ─────────┘
   └──► store ─────────┘
```

- `core` depends on nothing in the workspace and does no I/O. If a function
  needs the network, the clock or the disk, it does not belong here. This is
  what keeps indicator math easy to test and possible to compile to WASM.
- `feeds` knows about exchanges. It never knows about clients or screens.
- `engine` knows about market state and screens. It never opens sockets.
- `store` knows about SQL. Nothing else writes SQL.
- `server` wires everything together. Route handlers stay thin: parse,
  call into a crate, map the result to a response.

## Data flow

1. **Feeds.** Each adapter connects to its exchange, backfills recent candles
   over REST, then streams tickers and candles over WebSocket. It converts
   exchange messages into `core::market::MarketEvent` and sends them on a
   bounded `mpsc` channel. On disconnect it reports `Status { connected:
   false }`, waits with exponential backoff plus jitter, and reconnects.
2. **Engine.** A single task owns a `HashMap<pair_id, SymbolState>`. Only
   this task mutates market state, so there are no locks. Every 250 ms, if
   anything changed, it builds an immutable `Snapshot` (one `Row` per pair,
   plus the previous snapshot's rows) and publishes `Arc<Snapshot>` through
   a `tokio::sync::watch` channel.
   Rows whose exchange feed is down keep their last values and carry
   `stale: true`. The same snapshot also holds one row per coin (pairs that
   share a base asset, merged), built once here for screens that ask for
   it. Market cap and global numbers arrive as events from the CoinGecko
   and alternative.me tasks (ADR 0018), the same way feeds send prices. The
   last good numbers are saved in the database and sent to the engine at
   start, so a restart does not wait on those sources. Futures numbers
   (ADR 0019) come from their own task, which reads funding and open
   interest every minute, keeps liquidation streams open, and sends each
   coin's funding and open interest to the engine the same way. It also
   publishes a board for the Futures page through its own `watch` channel,
   and stores open interest every 5 minutes for the 24h change and history.
   The engine counts what operators need to watch (snapshot build time,
   feed disconnects, how far behind each feed's last event is) in plain
   atomic counters in `screeners-core::metrics`. The server adds client
   counts, bytes sent and its own share of the delay, and serves them as
   Prometheus text on `METRICS_ADDR` (port 9100 in Compose, bound to
   127.0.0.1 and never routed by Caddy).
3. **Server.** Each WebSocket client gets its own task. When a new
   snapshot arrives, the rows for the client's screen are filtered, sorted
   and limited, compared with what the client already has, and sent as
   either a full `snapshot` or a `delta` (changed rows, removed ids, and
   the new order only if it changed). Rows go out as patches: only the
   columns the client shows, and in a delta only the values that changed
   (ADR 0020). Clients on the same screen share that work: each update is
   built and encoded once per screen and snapshot, and the same bytes go to
   every client at that snapshot (ADR 0022).
   A client can also watch one pair's order book and trades. The server
   keeps one upstream connection per watched pair (Binance's partial book
   and aggregated trade streams), shared by every viewer and closed 30
   seconds after the last one leaves.
4. **Web worker.** The browser worker owns the WebSocket, decodes
   MessagePack, applies deltas to its own copy of the rows and posts an
   ordered array to the main thread at most 4 times a second.
5. **UI.** A Zustand store holds the rows. The table is virtualized, so only
   visible rows render, and each cell compares its own previous value to
   decide whether to flash.

## Accounts, sync and alerts

```
 browser                                  server                          PostgreSQL
 ───────                                  ──────                          ──────────
 passkey prompt ◄── options ─────────── /auth/*/start  (challenge kept 5 min in memory)
 credential ──────────────────────────► /auth/*/finish ─ verify ─ session ─► sessions (hash only)
 localStorage ◄─► features/*/sync.ts ◄─► /me/data/{key} ◄──────────────────► user_data
 Alert button ─────────────────────────► /me/alerts ──────────────────────► screens + alerts
                                         alert engine: every 5 s, filter the
 toast, bell, desktop ◄── alert ─ /ws ◄── snapshot per alert, diff, cooldown ─► alert_events
   notification                           └─ signed webhook (own task) ──► user's https endpoint
```

- **Passkeys** are discoverable, so signing in needs no name. Sessions are
  random tokens in an `HttpOnly` cookie; the database keeps only their
  SHA-256 hash. Writes must carry a matching `Origin` (ADR 0010).
- **Sync** is per document: `watchlist`, `table.columns`, `chart.prefs` and
  `drawings:<pair id>`. On sign-in the account copy wins (watchlists are
  merged); after that each change is saved a moment later. Signed out,
  everything stays in `localStorage` as before.
- **Alerts** reuse the screen code with no sort and no limit, so membership
  means "passes the filters". A WebSocket opened while signed in receives
  that user's alerts; the client reconnects after sign-in or sign-out
  (ADR 0011).

## Chart data

```
 browser                         server                                  Binance
 ───────                         ──────                                  ───────
 GET /api/v1/candles  ───────►  CandleService ─ cache hit? ─ no ──────►  REST klines
   (500 bars, `end` to page        3 s for the newest page,
    back on scroll)                10 min for older pages,
                                   8 requests in flight at most

 watch_candles {pair, tf} ─────► Session ──► KlineHub.watch ─ first viewer? ─► SUBSCRIBE
                                                 │  one shared WebSocket,       on the stream
 candle {…, closed} ◄─────────── Session ◄──── broadcast per stream ◄────────── kline events
 pair_row {row}     ◄─────────── Session ◄──── engine snapshot (the pair's row)
 resync_candles     ◄─────────── Session ◄──── hub reconnected after a drop
```

- **KlineHub** (`crates/feeds/src/hub.rs`) keeps one upstream WebSocket per
  exchange for the table's candles and every open chart. It is generic over
  a `StreamProtocol`, which knows the exchange's stream names, control
  messages, batch size and keepalive. Streams are reference counted: the
  first viewer subscribes, the last one unsubscribes. Control messages go
  out in batches at most four times a second, and a subscribe that is
  cancelled before it is sent never goes out at all. On reconnect every live
  stream is subscribed again and viewers get `resync_candles`. The
  bookkeeping lives in a small `Registry` struct with no I/O, so it is unit
  tested directly.
- **Stored candles.** Closed 1-minute candles go to TimescaleDB, with hourly
  and daily rollups. If the exchange cannot answer a history request, the
  chart is served from there (ADR 0012).
- **One chart per connection.** A new `watch_candles` replaces the old one,
  so a client never holds two streams.
- **In the browser**, `ChartController` owns the chart library instance.
  `useChart` loads history, pages back when fewer than 40 bars are left of
  the view, applies live candles with `series.update`, and reloads the tail
  after a resync. Drawings are anchored to (bar time, price), so they keep
  their place across timeframes and when older bars are prepended.

## Why snapshots and not shared maps

A `DashMap` or `RwLock<HashMap>` would let client tasks read live state
directly, but every read would contend with the writer during bursts. With
`watch<Arc<Snapshot>>`, the writer swaps one pointer and readers keep the
snapshot they hold for as long as they need it. Memory cost is one extra
copy of the rows (about 300 KB for 2,000 pairs) while old snapshots drain.

## Scaling plan

| Stage | Change |
|---|---|
| Now | One process runs feeds, engine and server |
| Many clients with the same screen | Cache `Screen::apply` results per `(screen hash, snapshot seq)` so identical screens are computed once per tick |
| More than one server node | Split feeds and engine into an `ingest` binary that publishes snapshots to Valkey pub/sub. Server nodes subscribe and keep the same `watch` interface internally |
| Long history | Done in part: closed candles are stored and serve as a fallback (ADR 0012). Next: backfill from the database first, fill gaps after downtime |
| More alerts | Group alerts with identical screens and evaluate each group once per check |

## Wire protocol

Types live in `crates/core/src/protocol.rs` and `crates/core/src/screen.rs`.
`make types` runs `ts-rs` and writes TypeScript definitions to
`web/src/lib/protocol/`. CI fails if the generated files are out of date, so
Rust and TypeScript cannot drift apart.

Frames are MessagePack maps with named fields (`rmp_serde::to_vec_named`).
Every message has a `type` field, for example:

```json
{ "type": "delta", "seq": 1042, "total": 87,
  "order": null,
  "upserts": [{ "id": "binance:BTC-USDT", "price": 97312.4, "rsi14": 61.2,
                "updated_at": 1798416000123 }],
  "removed": ["binance:DOGE-USDT"] }
```

Rows in `snapshot` and `upserts` are `RowPatch` values: the `id`, plus
whatever the client needs. A missing field keeps the value the client has;
`null` clears it. The screen's `columns` lists the optional fields to send.

## Adding an exchange

The shared runner (`crates/feeds/src/spot.rs`) does listing, top-N
selection, backfill, live candles, reconnects and status. An adapter only
describes the exchange (ADR 0009).

1. Create `crates/feeds/src/<exchange>/` with `mod.rs` and `wire.rs` (raw
   exchange structs, private to the module).
2. Implement `SpotApi` (pairs, tickers, candles with an end time, ticker
   stream or polling) and a `StreamProtocol` for the candle stream. If the
   exchange does not mark candles as closed, run them through `Closer`. If
   it has no candle stream at all, build bars from trades and take the open
   bar from REST through `StreamProtocol::seed`, as the Coinbase adapter
   does (ADR 0014).
3. Add the variant to `core::market::Exchange`, a `Venue` arm and default
   URLs in `VenueConfig::default_for`.
4. Add recorded message fixtures under `crates/feeds/tests/fixtures/` and
   tests that parse them.
5. Add the exchange to the `live-exchanges.yml` workflow and run it once.
   It stays off by default until that check is green.

## Adding an indicator column

1. Add the streaming indicator to `crates/core/src/indicators/` with tests
   against reference values.
2. Add a `Field` variant and a `Row` field in `core`.
3. Update `SymbolState` in `engine` to feed it.
4. Run `make types` and add the column in `web/src/features/screener/columns.tsx`.
