# Contributing

Thanks for helping. This page covers setup, how we work, and what a good
pull request looks like.

## Setup

- Rust stable (`rustup` picks it up from `rust-toolchain.toml`)
- Node 22 or newer and pnpm 11
- Docker, for the full stack and the database

```bash
cp .env.example .env
docker compose up -d db     # just the database
make dev-server             # terminal 1
make dev-web                # terminal 2, open http://localhost:5173
```

## Before you open a PR

```bash
make fmt
make lint
make test
```

CI runs the same checks plus `cargo deny` and CodeQL.

If you changed anything in `crates/core/src/protocol.rs` or
`crates/core/src/screen.rs`, run `make types` and commit the files it
changes in `web/src/lib/protocol/`. CI fails if they are out of date.

## Where code goes

Read [docs/architecture.md](docs/architecture.md). The short version:

- Math, types and screen logic: `crates/core` (no I/O allowed)
- Exchange adapters: `crates/feeds`
- Live state and per-client views: `crates/engine`
- SQL: `crates/store`
- HTTP, WebSocket and config: `crates/server`
- UI: `web/src/features/<feature>/`

## Style

- Small functions, clear names, comments that explain why rather than what.
- No `unwrap()` outside tests. Return errors and log them where they are
  handled.
- Every new indicator ships with tests against known values.
- Every new UI control works with the keyboard and has an accessible name.
- Write docs and comments in plain language. Short sentences. Skip filler.

## Commits and PRs

- One topic per PR. Small is better.
- Commit messages: imperative mood, under 72 characters for the first line,
  e.g. `Add ATR column to the screener table`.
- Link the issue the PR closes.
- For UI changes, include a screenshot or short clip of your own build.

## Research work

Research uses REA and follows the clean-room process in
[docs/research/README.md](docs/research/README.md). Research PRs contain a
note only, never captures. The person who writes a note should not be the
one who implements it in the same PR.

## Decisions

Changes that would be costly to reverse (a new database, a new language, a
new wire format) need an Architecture Decision Record in `docs/adr/`. Open a
draft PR with the record first so we can talk about it before code is
written.

## Conduct

Be kind and assume good intent. See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
