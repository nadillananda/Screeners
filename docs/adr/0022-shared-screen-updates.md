# 0022. Screen updates shared between clients

Status: Accepted, 2026-12-28.

## Context

Until now each client task filtered, sorted and diffed every snapshot for
its own screen (ADR 0004) and encoded the result itself. Most visitors keep
the default screen, so with 5,000 clients the server did the same work
5,000 times, four times a second. The load test (docs/perf.md) showed 4.9
cores in use, 1.2 GB of memory and 0.4 s of the delay spent in the server.

What a client is sent depends only on its screen, the last snapshot it was
brought up to, and the new snapshot: after a render, a `ScreenView` holds
exactly the rows of the snapshot it rendered. Two clients on the same
screen at the same snapshot are owed the same bytes.

## Decision

- **One feed per distinct screen** (`crates/server/src/shared_views.rs`).
  Clients with the same screen (compared as its JSON) share a `Feed`. The
  map holds weak references, so a feed goes away when its last client
  leaves or changes screens.
- **Updates cached by (from, to) snapshot.** A feed keeps the last 8
  snapshots its clients were sent. The first client to ask for an update
  from snapshot A to B builds it (a fresh `ScreenView` rendered at A, then
  at B) and encodes it to MessagePack once. Everyone else at A gets the
  same bytes.
- **A client that fell further behind gets a full snapshot,** the same as
  on connect. It replaces the client's rows, so nothing is lost.
- **Smaller socket buffers.** Read and write buffers are 16 KiB instead of
  the library's 128 KiB defaults. Client messages are at most 16 KiB and
  every send is flushed, so the larger buffers only cost memory.

## Options we passed on

- **One task per screen pushing to its clients.** Saves the per-client
  wake-up, but a slow client would hold up the others or need its own
  queue, which is what the per-client task already gives us.
- **Caching only the newest update.** Clients that are one or two
  snapshots behind would then all fall back to full snapshots, which are
  larger and make a slow client slower.

## Consequences

- Server CPU and memory now grow mostly with the number of distinct
  screens, not clients. The bytes sent still grow with clients.
- The cache is built under a lock. The first client for a new (from, to)
  pair renders while others on that screen wait for it, which is cheaper
  than each rendering on its own.
- A client that is more than 2 seconds behind gets a full snapshot rather
  than a merged delta. This is rare and only costs bytes.
- JSON replies (debug builds) are encoded per client from the shared
  message.
