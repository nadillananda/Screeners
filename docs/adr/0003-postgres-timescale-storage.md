# 0003. PostgreSQL with TimescaleDB for storage

Status: Accepted, 2026-12-23

## Context

We store two kinds of data: small relational data (users, passkeys, saved
screens, watchlists) and a growing pile of candles.

## Options

| Option | Good | Bad |
|---|---|---|
| PostgreSQL + TimescaleDB | One database for both, SQL, compression, continuous aggregates | Timescale features beyond the Apache core use the Timescale License |
| PostgreSQL + ClickHouse | ClickHouse is excellent for analytics | Two databases to run and back up |
| SQLite | Zero setup | Weak for concurrent writes and large time series |

## Decision

PostgreSQL 17 with the TimescaleDB extension. Access through `sqlx` with
plain SQL and embedded migrations.

## Consequences

- Self-hosters use the `timescale/timescaledb` image or install the
  extension. The relational tables work on plain PostgreSQL, so the candle
  migration is the only one that needs Timescale.
- Valkey handles short-lived data (sessions, rate limits, pub/sub). Nothing
  durable goes there.
