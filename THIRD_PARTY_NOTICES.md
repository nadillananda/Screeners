# Third-party notices

Screeners is MIT licensed. It builds on the open-source work below, each
under its own license. `cargo deny` checks every Rust dependency against an
allow list of permissive licenses in CI; `pnpm-lock.yaml` pins the web
dependencies.

## Notable dependencies

| Project | Used for | License |
|---|---|---|
| [Lightweight Charts](https://github.com/tradingview/lightweight-charts) | Chart rendering, scales and panes | Apache-2.0. Its attribution logo stays visible on every chart, as its license notice asks. |
| [React](https://react.dev) | Web UI | MIT |
| [TanStack Table and Virtual](https://tanstack.com) | Screener table and row virtualization | MIT |
| [Zustand](https://github.com/pmndrs/zustand) | Client state | MIT |
| [@msgpack/msgpack](https://github.com/msgpack/msgpack-javascript) | WebSocket message decoding | ISC |
| [Tokio](https://tokio.rs), [Axum](https://github.com/tokio-rs/axum), [tower-http](https://github.com/tower-rs/tower-http) | Server runtime and HTTP | MIT |
| [sqlx](https://github.com/launchbadge/sqlx) | PostgreSQL access | MIT or Apache-2.0 |
| [tokio-tungstenite](https://github.com/snapview/tokio-tungstenite) | Exchange WebSocket client | MIT |
| [ts-rs](https://github.com/Aleph-Alpha/ts-rs) | TypeScript types from Rust | MIT |
| [Caddy](https://caddyserver.com) | Reverse proxy and TLS (Docker image) | Apache-2.0 |
| [TimescaleDB](https://github.com/timescale/timescaledb) | Candle storage (Docker image) | Apache-2.0 core; compression and retention policies use the Timescale License |

## Fonts and artwork

| Asset | Source | License |
|---|---|---|
| Wordmark letterforms in the Screeners logo | [Space Grotesk](https://github.com/floriankarsten/space-grotesk) Bold, converted to outlines by `scripts/brand/build_logo.py` | SIL Open Font License 1.1 |
| Logo mark and icons | Drawn for this project | MIT, as part of this repository |

The font file itself is not distributed with Screeners; only the outlined
letter shapes are.
