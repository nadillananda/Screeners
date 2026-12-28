# 0004. In-memory snapshots and MessagePack over WebSocket

Status: Accepted, 2026-12-23

## Context

Live state changes many times per second. Clients each want a different
filtered and sorted slice of it.

## Decision

- One engine task owns all live state and publishes an immutable
  `Arc<Snapshot>` every 250 ms through a `tokio::sync::watch` channel.
- Each client task filters the latest snapshot for its own screen and sends
  only what changed since its last message. (Since ADR 0022 that work is
  shared by clients on the same screen.)
- Frames are MessagePack maps. JSON text frames are accepted in debug builds
  so you can poke the server with `websocat`.

## Options we passed on

- **Shared `RwLock` or `DashMap`.** Readers and the writer contend during
  bursts.
- **Protobuf.** Smaller frames, but adds a code generation step on both
  sides. `ts-rs` plus MessagePack gives typed messages with no extra
  toolchain.
- **Server-Sent Events.** One-way only. We need the client to change its
  screen without reconnecting.

## Consequences

- Worst-case update delay is one tick (250 ms) plus network time.
- Many clients with the same screen repeat work. The fix (a per-tick result
  cache keyed by screen hash) is planned in `architecture.md`.
