# Architecture

This page explains how the pieces fit together and where new code should go.
Read the [PRD](PRD.md) first for the why.

## Folder layout

```
screeners/
├── crates/                    Rust workspace
│   ├── core/                  screeners-core: types, indicators, screen logic, wire protocol. No I/O.
│   ├── feeds/                 screeners-feeds: exchange adapters, chart history client, live candle hub
│   ├── engine/                screeners-engine: owns live market state, publishes snapshots, builds per-client views
│   ├── store/                 screeners-store: PostgreSQL access and SQL migrations
│   └── server/                screeners-server: the binary. HTTP, WebSocket, candle cache, config, limits
├── web/                       React + TypeScript client
│   └── src/
│       ├── app/               App shell and layout
│       ├── components/        Logo, icons, menu, dialog, shared button styles
│       ├── features/screener/ Table, controls, summary strip, store
│       ├── features/chart/    Chart page, controller, indicators, drawing tools
│       ├── lib/               API client, stream client, router, theme, storage, generated protocol types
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
   anything changed, it builds an immutable `Snapshot` (one `Row` per pair)
   and publishes `Arc<Snapshot>` through a `tokio::sync::watch` channel.
   Rows whose exchange feed is down keep their last values and carry
   `stale: true`.
3. **Server.** Each WebSocket client gets its own task holding a
   `ScreenView`. When a new snapshot arrives, the view filters, sorts and
   limits the rows for that client's screen, compares them with what the
   client already has, and sends either a full `snapshot` or a `delta`
   (changed rows, removed ids, and the new order only if it changed).
4. **Web worker.** The browser worker owns the WebSocket, decodes
   MessagePack, applies deltas to its own copy of the rows and posts an
   ordered array to the main thread at most 4 times a second.
5. **UI.** A Zustand store holds the rows. The table is virtualized, so only
   visible rows render, and each cell compares its own previous value to
   decide whether to flash.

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

- **KlineHub** (`crates/feeds/src/binance/hub.rs`) keeps one upstream
  WebSocket for all charts. Streams are reference counted: the first viewer
  subscribes at Binance, the last one unsubscribes. Control messages go out
  in batches at most four times a second (Binance allows five), and a
  subscribe that is cancelled before it is sent never goes out at all. On
  reconnect every live stream is subscribed again and viewers get
  `resync_candles`. The bookkeeping lives in a small `Registry` struct with
  no I/O, so it is unit tested directly.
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
| Long history | Engine writes closed candles to TimescaleDB in batches. Backfill reads from the database before falling back to exchange REST |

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
  "upserts": [{ "id": "binance:BTC-USDT", "price": 97312.4, "...": "..." }],
  "removed": ["binance:DOGE-USDT"] }
```

## Adding an exchange

1. Create `crates/feeds/src/<exchange>/` with `rest.rs`, `stream.rs` and
   `wire.rs` (raw exchange structs, private to the module).
2. Implement the `Feed` trait.
3. Add the variant to `core::market::Exchange`.
4. Add recorded message fixtures under `crates/feeds/tests/fixtures/` and a
   test that parses them.
5. Register the adapter in `crates/server/src/main.rs` behind a config flag.

## Adding an indicator column

1. Add the streaming indicator to `crates/core/src/indicators/` with tests
   against reference values.
2. Add a `Field` variant and a `Row` field in `core`.
3. Update `SymbolState` in `engine` to feed it.
4. Run `make types` and add the column in `web/src/features/screener/columns.tsx`.
