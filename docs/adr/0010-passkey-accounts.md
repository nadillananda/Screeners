# 0010. Passkey accounts and cookie sessions

Status: Accepted, 2026-12-23. Extends 0008.

## Context

Accounts (PRD F8) let a watchlist, column layout, chart settings and
drawings follow a person between devices, and give alerts an owner. The app
must keep working without an account, and we do not want to hold passwords
or run an email service.

## Options

| Option | Good | Bad |
|---|---|---|
| Passwords | Familiar | Hashing, resets, breach exposure, and an email service for resets |
| Email magic links | No password | Needs outbound email, and the inbox becomes the password |
| Passkeys (WebAuthn) only | Phishing resistant, nothing secret on the server, synced by password managers | People without a passkey-capable device cannot sign up |
| An outside identity provider | Little code | Ties every self-hosted install to a third party |

## Decision

- Passkeys only, through `webauthn-rs` with discoverable credentials: sign-in
  needs no username, the browser offers the passkeys it has for the site.
  User verification is required.
- The relying party ID and origin come from `PUBLIC_URL`. On localhost any
  port is allowed so Vite and Docker both work.
- The challenge between "start" and "finish" lives in server memory for
  five minutes, keyed by a random id in a short-lived `SameSite=Strict`
  cookie. It is used once.
- A session is a random 256-bit token in an `HttpOnly`, `Secure`,
  `SameSite=Lax` cookie, valid for 30 days. Browsers also accept `Secure`
  cookies from `http://localhost`, so development works without TLS;
  older Safari releases do not, so use another browser for local work
  there. The
  database stores only its SHA-256 hash, so a database leak does not leak
  live sessions. Expired rows are removed hourly.
- CSRF: every state-changing request must carry an `Origin` that matches the
  site (or `ALLOWED_ORIGINS`). A write that carries the session cookie but
  no `Origin` is refused, since browsers always send one.
- Synced data lives in a small key-value table (`user_data`), at most 500
  keys and 48 KB per value per user, so drawings for each coin can be saved
  on their own.
- Deleting an account deletes its passkeys, sessions, synced data, saved
  screens and alerts.

## Consequences

- No email column, no password column. A user row is an id, a display name
  and timestamps.
- Signed-out use is unchanged: data stays in `localStorage` (0008). On
  sign-in, watchlists are merged; for columns, chart settings and drawings
  the account copy wins when it has one, and otherwise this browser's copy
  is uploaded.
- Losing every passkey means losing the account. The settings page pushes
  people to add a second passkey and will not remove the last one.
- `webauthn-rs` is MPL-2.0. That is file-level copyleft: we use it unchanged
  and our code stays MIT. `deny.toml` allows MPL-2.0 for those crates only.
