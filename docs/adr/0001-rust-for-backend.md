# 0001. Rust for the backend and market engine

Status: Accepted, 2026-12-23

## Context

The server holds live state for thousands of pairs, receives bursts of
exchange messages, and pushes updates to thousands of WebSocket clients. It
runs on small self-hosted machines. Pauses or memory spikes show up directly
as a laggy table.

## Options

| Option | Good | Bad |
|---|---|---|
| Rust (Tokio, Axum) | No GC pauses, low memory per connection, strong types, memory safety | Slower to write, smaller hiring pool |
| Go | Simple, fast to build, good concurrency | GC pauses under allocation-heavy load, weaker type system for protocol modeling |
| Node.js / Bun | Same language as the UI | Single-threaded hot loop, GC pauses, higher memory per socket |
| Elixir | Great for many connections | Number crunching for indicators is slow without NIFs |

## Decision

Rust for everything server-side. Indicator math and screen logic go in a
pure library crate so they can also be compiled to WebAssembly later.

## Consequences

- Contributors need Rust for backend work. The web client can be developed
  against a running Docker image without installing Rust.
- We get `ts-rs` to generate TypeScript types from the same structs the
  server serializes.
