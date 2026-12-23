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
| [0004](0004-snapshots-and-msgpack.md) | In-memory snapshots and MessagePack over WebSocket | Accepted |
| [0005](0005-clean-room-research.md) | Clean-room research with REA | Accepted |
