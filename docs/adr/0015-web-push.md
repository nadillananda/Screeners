# 0015. Web Push for alerts, tied to sign-in sessions

Status: Accepted, 2026-12-26. Extends 0011; changes session lifetime from 0010.

## Context

Alerts reached open tabs and webhooks (0011). People also want them with
no tab open, on desktop and phone, which is what the Web Push standard
does: the browser hands the site a push service URL and keys, and the site
sends encrypted messages there.

## Decision

- **Standards only, no vendor SDK.** Messages are encrypted per browser
  with `aes128gcm` (RFC 8291) and requests carry a VAPID token (RFC 8292).
  Both are implemented in `crates/server/src/push.rs` with RustCrypto crates
  already in the tree (p256, hkdf, aes-gcm). The encryption is tested
  against the example in RFC 8291, byte for byte.
- **One server key.** The VAPID key is made on first start and kept in the
  `server_keys` table, so restarts and extra servers share it (changing it
  would break every subscription). `VAPID_PRIVATE_KEY` can supply one
  instead. `VAPID_SUBJECT` names a contact for push services and defaults
  to `PUBLIC_URL` when that is https.
- **Subscriptions belong to the sign-in session.** A row in
  `push_subscriptions` points at the session that turned push on and is
  deleted with it. So signing out, "sign out everywhere" and session expiry
  all stop push on that browser, and another person signing in on the same
  browser never gets someone else's alerts. Signing back in as the same
  person turns push back on, because the browser remembers who turned it
  on. Up to 10 browsers per account.
- **Sessions now renew while used.** To keep that from cutting people off,
  a session lasts 30 days from its last use instead of from sign-in: the
  app's `/me` call on each load moves the expiry and refreshes the cookie.
  A session never lasts more than a year.
- **Delivery.** The alert engine builds one notification per alert per
  check (up to four coins listed, then "and N more") and sends it to every
  browser of the user, unless the alert has push turned off. Push service
  URLs come from browsers, so requests go through the same guard as
  webhooks: https, public addresses only, pinned connection, no redirects.
  A 404 or 410 deletes the subscription; ten failures in a row do too.
- **One notification, not two.** With push on, an open tab stops showing
  its own desktop notification and leaves it to the service worker.
- **The service worker does nothing else.** `public/sw.js` shows
  notifications and opens the right page on click. It caches nothing and
  never handles page requests.

## Consequences

- Push needs https, or `localhost` during development. On plain http the
  bell explains why it is unavailable.
- Push services see only ciphertext and timing. The notification text is
  short and names the screen and coins, not the account.
- Safari on iOS only offers push to sites added to the Home Screen.
- Tested end to end in Chrome on 2026-12-26: subscribe through Google's
  push service, a test notification decrypted and shown by the service
  worker, removal on sign-out, return on sign-in, and turning it off.
