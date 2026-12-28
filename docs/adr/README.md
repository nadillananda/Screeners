# Architecture decision records

Short notes on choices that would be costly to change later. Each record says
what we picked, what else we looked at, and what we gave up.

To add one, copy the newest file, bump the number, and open a pull request.
Records are never edited after they are accepted. If a decision changes,
write a new record that replaces the old one and link the two.

| # | Decision | Status |
|---|---|---|
| [0001](0001-rust-for-backend.md) | Rust for the backend and market engine | Accepted |
| [0002](0002-react-typescript-web.md) | React and TypeScript for the web client | Accepted |
| [0003](0003-postgres-timescale-storage.md) | PostgreSQL with TimescaleDB for storage | Accepted |
| [0004](0004-snapshots-and-msgpack.md) | In-memory snapshots and MessagePack over WebSocket | Accepted; more candle feeds by 0016, rows as patches by 0020 |
| [0005](0005-clean-room-research.md) | Clean-room research with REA | Narrowed by 0006 |
| [0006](0006-research-scope-after-terms-check.md) | Research scope after the terms check | Accepted |
| [0007](0007-chart-library-and-drawing-layer.md) | Chart library and our own drawing layer | Accepted |
| [0008](0008-browser-storage-until-accounts.md) | Watchlist, drawings and chart settings in the browser | Extended by 0010 |
| [0009](0009-multi-exchange-feeds.md) | One feed design for every exchange | Accepted; Coinbase added by 0014 |
| [0010](0010-passkey-accounts.md) | Passkey accounts and cookie sessions | Accepted; license note replaced by 0013, session lifetime by 0015, email fallback added by 0017 |
| [0011](0011-alerts-and-webhooks.md) | Alerts evaluated on the server, with signed webhooks | Accepted; Web Push added by 0015 |
| [0012](0012-candle-storage.md) | Store closed candles and serve charts from them as a fallback | Accepted |
| [0013](0013-mpl-license.md) | License the project under MPL-2.0 | Accepted |
| [0014](0014-coinbase-candles-from-trades.md) | Coinbase candles built from trades | Accepted |
| [0015](0015-web-push.md) | Web Push for alerts, tied to sign-in sessions | Accepted |
| [0016](0016-several-candle-feeds.md) | Several candle feeds per connection | Accepted |
| [0017](0017-email-sign-in.md) | Email sign-in as a fallback to passkeys | Accepted |
| [0018](0018-coin-and-market-data-sources.md) | Coin and market-wide data from CoinGecko and alternative.me | Accepted |
| [0019](0019-read-only-futures-data.md) | Read-only futures market data | Accepted |
| [0020](0020-rows-as-patches.md) | Rows as patches: only shown and changed fields | Accepted |
| [0021](0021-more-timeframes-over-rest.md) | More timeframes over REST, not more streams | Accepted |
| [0022](0022-shared-screen-updates.md) | Screen updates shared between clients | Accepted |
