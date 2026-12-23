# 0011. Alerts evaluated on the server, with signed webhooks

Status: Accepted, 2026-12-23

## Context

PRD F9: tell a user when a coin enters or leaves one of their screens, even
when the page is in the background, and optionally call their own service.

## Decision

**Evaluation.** One task, `crates/server/src/alerts.rs`, holds every active
alert. Every 5 seconds it filters the latest engine snapshot once per alert
and compares the set of matching coins with the previous check.

- A coin is "in" when it passes the filters. Sort order and the row limit
  are ignored, so a coin does not "leave" because others ranked above it.
- Nothing is checked until the feeds have been up for two minutes, so
  indicators filling in after a restart do not look like coins entering.
- The first check of a new or changed alert only records a baseline.
- The same coin and direction fire at most once per 15 minutes per alert,
  and one check reports at most 20 coins per alert. A coin hovering at a
  filter's edge cannot flood anyone.
- An alert needs at least one filter, or a watchlist, to mean anything.

**Delivery.**

- Events are stored (kept 30 days) and pushed over the WebSocket to the
  user's open tabs. The page shows a toast, a count on the bell and, if the
  user turned it on, a desktop notification while the tab is hidden.
- A webhook, if set, receives a JSON POST per batch, signed with
  HMAC-SHA256 over `<timestamp>.<body>` using a per-alert secret
  (`X-Screeners-Timestamp`, `X-Screeners-Signature: sha256=<hex>`).

**Webhook safety.** The URL comes from a user, so the server must not be
used to reach its own network:

- `https` only, no credentials in the URL, at most 500 characters.
- Every address the host resolves to must be public. Loopback, private,
  link-local (including cloud metadata at 169.254.169.254), carrier-grade
  NAT, multicast, reserved, documentation and NAT64 ranges are refused, and
  so are IPv4-mapped IPv6 forms of them.
- The request is pinned to the checked address, so a DNS answer that
  changes between the check and the connection cannot slip through.
- No redirects, a 3 s connect and 5 s total timeout, at most 16 deliveries
  in flight. Deliveries run in their own tasks and never hold up checks.
- After 10 failures in a row the webhook pauses and the UI shows the last
  error. Saving the address again resumes it.

## Options not taken

- **Web Push** (notifications with no tab open) needs a service worker and
  VAPID keys. Planned; the event pipeline already supports another channel.
- **Evaluating alerts in the browser** would stop when the tab closes.

## Consequences

- Alert cost grows with alerts times rows every 5 seconds. With 20 alerts
  per user that is fine for a single node; a busy public instance would
  group identical screens first, like the planned screen cache.
