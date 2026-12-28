<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/brand/logo-dark.svg">
  <img src="docs/assets/brand/logo-light.svg" alt="Screeners" height="56">
</picture>

**An open-source crypto screener with live charts that you can run yourself.**

Filter and sort coins by price action and indicators, then open any coin in a
full chart with indicators and drawing tools. Everything updates live.

</div>

![The screener: market summary strip, preset screens, filters and a live table of coins](docs/assets/screener.jpg)

![A BTC/USDT chart on the 4 hour timeframe with a Fibonacci retracement, a trend line, EMAs, RSI and MACD](docs/assets/chart.jpg)

> Status: early but usable. The screener, charts, share links, passkey
> accounts and alerts work. OKX, Bybit, Kraken and Coinbase are built but
> off by default; see the [roadmap](docs/PRD.md#15-milestones).

## What you can do

**Screen the market**

- Live 24h stats for every Binance spot pair in USDT, USDC and USD
- For the 200 most traded pairs: price change over 1h, 4h, 7 days and 30
  days; RSI 14 on 15m, 1h, 4h and 1d; distance from EMA 20, EMA 50 and the
  50- and 200-day EMAs; ATR 14, relative volume and buy share, all updating
  with the live price
- Presets (top gainers, top losers, volume spike, oversold, overbought), quick
  quote tabs, search with the `/` key, and custom filters
- Market cap and rank (CoinGecko), and one row per coin with the price gap
  between its pairs
- A summary strip with total market cap, BTC dominance, the Fear & Greed
  Index, market breadth, 24h volume and an average-RSI gauge
- A watchlist with stars, CSV download, and share any screen as a link
- Columns in groups you can show at once, hide, drag into any order and
  resize; the layout travels with a shared link, and "Show more" reaches
  every pair

**See the whole market**

- A heatmap of the top coins, sized by market cap or volume and colored by
  the price change over 1h to 30 days
- An RSI map: the busiest coins placed by RSI 14 on 15m, 1h, 4h or 1d, with
  a sortable table of all four
- A futures page with funding rates, open interest (with 1h, 4h and 24h
  change and a 30-day history), liquidations and long/short ratios from
  Binance, Bybit, OKX and Hyperliquid; funding and open interest are also
  screener columns. Read-only market data: no orders, no API keys

**Chart any coin**

- A side panel with the coin's markets and the price gap between them, the
  live order book with a depth chart, and large trades above a size you
  pick (book and trades on Binance pairs for now)
- Timeframes from 1 minute to 1 week; ten chart types including Heikin
  Ashi, baseline and step line; linear, log, percent and indexed scales,
  which can be flipped
- 27 indicators, each with its own settings: moving averages (SMA, EMA,
  WMA, Hull, volume-weighted), Bollinger, Keltner and Donchian channels,
  VWAP, Parabolic SAR, SuperTrend, pivot points, a volume profile of what is
  on screen, RSI, Stochastic RSI, MACD, Stochastic, ADX, Aroon, ATR, OBV,
  MFI, Chaikin Money Flow, CCI, Williams %R and rate of change
- 22 drawing tools in grouped menus: lines, arrows, channels, a regression
  channel, a pitchfork, shapes, Fibonacci retracement and extension,
  measures, long and short positions, anchored VWAP, notes and price labels
- Turn a horizontal line into a price alert with one click (fires once, then
  pauses; change that in the bell)
- Compare up to three coins on one chart, or show two or four charts at once
  (other timeframes of the same coin, or other coins) with linked crosshairs
- Replay: pick a past bar and play the chart forward to practice reading it
- Magnet snapping, undo and redo, duplicate, lock and hide, a list of every
  drawing, and drawings saved per coin
- Countdown to the bar close, UTC or local time, an optional watermark;
  older history loads as you scroll back; save the chart as an image

**Keep it with an account (optional)**

- Sign up and sign in with a passkey: your fingerprint, face or screen lock.
  No email, no password
- Watchlist, columns, chart settings and drawings follow you to every device
- "My screens" lists what you shared or put an alert on
- Add passkeys for other devices, sign out everywhere, or delete the account
  and its data
- Optional email sign-in as a backup when your passkeys are not at hand
  (when the server has email set up)

**Get alerts**

- Turn any screen with a filter into an alert: get told when a coin starts
  or stops matching it, every time or just once, with an optional end date
- Alerts show up live in every open tab, and with Web Push on your phone or
  desktop even when Screeners is closed (needs https or localhost)
- Optional webhook per alert, signed with HMAC-SHA256, to feed your own bot

**Use it comfortably**

- Dark and light themes, a colorblind-safe palette, full keyboard use
- Works on phones: tables scroll sideways with the symbol column pinned
- Chart shortcuts: letter keys pick tools (`T` trend line, `H` horizontal
  line, `F` Fibonacci, and more), `Esc` cancels, `Del` removes, `Ctrl`/`Cmd`
  + `Z` undoes and + `D` duplicates, `Shift` + `R` starts a replay; press `?`
  on a chart for the full list

## Quick start

You need Docker.

```bash
git clone https://github.com/nadillananda/Screeners.git
cd Screeners
cp .env.example .env        # set POSTGRES_PASSWORD
docker compose up --build
```

Open <http://localhost:8080>. Prices show up within seconds and indicators
fill in once history has loaded. If port 8080 is taken, run
`WEB_PORT=8088 docker compose up --build` instead.

Prices come from Binance's public market-data hosts by default. To add OKX,
Bybit, Kraken or Coinbase, set `EXCHANGES=binance,okx,bybit,kraken,coinbase`.
On a server, set `PUBLIC_URL` to the address people open (for example
`https://screeners.example.com`): passkeys only work on that address. All
settings are listed in `.env.example`.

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
| Chart data | Cached history over REST, live candles from a shared exchange stream |
| Wire format | MessagePack over WebSocket, TypeScript types generated with `ts-rs` |
| Web | React, TypeScript, Vite, TanStack Table and Virtual, Zustand |
| Charts | Lightweight Charts v5 with our own drawing layer and indicator math |
| Storage | PostgreSQL 17 with TimescaleDB: accounts, screens, alerts, candles with hourly and daily rollups |
| Accounts | Passkeys with webauthn-rs, sessions in `HttpOnly` cookies |
| Edge | Caddy with automatic HTTPS and a strict CSP |

```
crates/core     types, indicators, screens, protocol (no I/O)
crates/feeds    shared spot runner, Binance, OKX, Bybit, Kraken and Coinbase adapters, candle hub
crates/engine   live state, snapshots, per-client views, market summary
crates/store    PostgreSQL and migrations
crates/server   the binary: HTTP, WebSocket, passkeys, alerts, candle cache, limits
web/            React client (features/screener, chart, account, alerts)
infra/          Dockerfiles and Caddy config
docs/           PRD, architecture, decision records, research notes, brand
tools/loadtest  WebSocket load test
```

More detail:

- [Product requirements](docs/PRD.md)
- [Architecture](docs/architecture.md)
- [Decision records](docs/adr/README.md)
- [Research notes](docs/research/README.md)
- [Brand and logo](docs/assets/brand/README.md)
- [Deployment notes](infra/README.md)
- [Performance and load test results](docs/perf.md)

## About this project

Screeners is independent. It is not affiliated with any trading platform and
does not copy one. Its tools (candlestick charts, trend lines, Fibonacci
levels, RSI and so on) are standard in trading software and are built here
from their public definitions. We use [REA](https://github.com/morluto/rea)
to study our own app, and only look at other sites as ordinary visitors when
their terms allow it. See [DISCLAIMER.md](DISCLAIMER.md).

## Contributing

Bug reports, ideas and pull requests are welcome. Start with
[CONTRIBUTING.md](CONTRIBUTING.md).

## License

[Mozilla Public License 2.0](LICENSE). You can use Screeners in any
project, open or closed. If you change its files and share the result, those
files stay under MPL-2.0 and their source has to be available. Versions
before 2026-12-26 were MIT and stay MIT. Not financial advice. Third-party
licenses are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
