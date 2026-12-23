# Screeners

An open-source crypto screener you can run yourself. A live table of coins
that you filter and sort by price action and technical indicators, updating
in place as the market moves.

The product is modeled on how the TradingView screener behaves. We study
that behavior from the outside with [REA](https://github.com/morluto/rea),
write it down in our own words, and build our own version from those notes.
No TradingView code, data or assets are used, and the app never contacts
TradingView. Prices come straight from public exchange APIs.

> Status: early. The data pipeline and the live table work. Saved screens,
> accounts and more exchanges are on the [roadmap](docs/PRD.md#15-milestones).

![Screeners showing the top gainers screen with live prices, 24h change, volume, RSI, EMA distance, ATR and relative volume](docs/assets/screener.jpg)

## What it does today

- Live 24h stats for every Binance spot pair in the quote assets you pick
- RSI 14, EMA 20/50 distance, ATR 14 and relative volume for the top 200 pairs
  by volume, updating with the open candle
- Server-side filters (`>`, `>=`, `<`, `<=`, `between`) and sorting
- Saved screens with short share links (REST API; the UI for it is next)
- Rows from a dropped exchange feed stay visible and are marked stale
- Five preset screens: top gainers, top losers, volume spike, oversold,
  overbought
- Smooth with thousands of rows: the WebSocket runs in a Web Worker and the
  table is virtualized
- Colorblind-safe palette toggle, keyboard shortcut `/` to add a filter

## Quick start

You need Docker.

```bash
git clone https://github.com/nadillananda/screeners.git
cd screeners
cp .env.example .env        # set POSTGRES_PASSWORD
docker compose up --build
```

Open <http://localhost:8080>. The first numbers show up within a few seconds;
indicators fill in once candle history has loaded.

Prices come from Binance's public market-data hosts by default. To use the
main Binance hosts instead, see `.env.example`.

## Developing

| Part | Needs | Run |
|---|---|---|
| Server | Rust stable | `make dev-server` (works without a database; saved screens are off) |
| Web | Node 22+, pnpm 11 | `make dev-web`, then open <http://localhost:5173> |
| Everything | Docker | `make up` |

`make test` and `make lint` run what CI runs. `make types` regenerates the
TypeScript protocol types after you change Rust message types.

## How it is built

| Layer | Choice |
|---|---|
| Market engine and API | Rust, Tokio, Axum |
| Indicators, screen logic, protocol | `screeners-core`, a Rust crate with no I/O |
| Live state | One engine task, immutable snapshots over a `watch` channel |
| Wire format | MessagePack over WebSocket, types generated for TypeScript with `ts-rs` |
| Web | React, TypeScript, Vite, TanStack Table and Virtual, Zustand |
| Storage | PostgreSQL 17 with TimescaleDB |
| Cache and fan-out (planned) | Valkey |
| Edge | Caddy with automatic HTTPS and a strict CSP |

```
crates/core     types, indicators, screens, protocol (no I/O)
crates/feeds    exchange adapters
crates/engine   live state, snapshots, per-client views
crates/store    PostgreSQL and migrations
crates/server   the binary: HTTP, WebSocket, config, limits
web/            React client
infra/          Dockerfiles and Caddy config
docs/           PRD, architecture, decision records, research notes
```

More detail:

- [Product requirements](docs/PRD.md)
- [Architecture](docs/architecture.md)
- [Decision records](docs/adr/README.md)
- [Research playbook with REA](docs/research/README.md)
- [Deployment notes](infra/README.md)

## Contributing

Bug reports, research notes and pull requests are welcome. Start with
[CONTRIBUTING.md](CONTRIBUTING.md). Please read the clean-room rules before
doing any research work.

## License

[MIT](LICENSE). Not financial advice. See [DISCLAIMER.md](DISCLAIMER.md).
