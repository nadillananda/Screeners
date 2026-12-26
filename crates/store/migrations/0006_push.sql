-- Web Push: browsers that turned notifications on, and the server's keys.

CREATE TABLE push_subscriptions (
    id         uuid PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- The sign-in session of the browser. Signing out, "sign out everywhere"
    -- and session expiry all end push on that browser with it.
    session_hash bytea NOT NULL REFERENCES sessions (token_hash) ON DELETE CASCADE,
    -- The push service URL. Anyone holding it can queue messages for that
    -- browser (they stay unreadable without the keys below), so it is
    -- treated like a secret and never logged.
    endpoint   text NOT NULL UNIQUE CHECK (char_length(endpoint) <= 2048),
    -- The browser's P-256 public key (65 bytes) and auth secret (16 bytes).
    p256dh     bytea NOT NULL CHECK (octet_length(p256dh) = 65),
    auth       bytea NOT NULL CHECK (octet_length(auth) = 16),
    label      text CHECK (label IS NULL OR char_length(label) BETWEEN 1 AND 64),
    created_at timestamptz NOT NULL DEFAULT now(),
    last_ok_at timestamptz,
    -- Consecutive failed deliveries; the subscription is dropped at 10.
    failures   integer NOT NULL DEFAULT 0
);
CREATE INDEX push_subscriptions_user_idx ON push_subscriptions (user_id);
CREATE INDEX push_subscriptions_session_idx ON push_subscriptions (session_hash);

-- Secrets the server creates once and keeps, such as its VAPID key.
CREATE TABLE server_keys (
    name       text PRIMARY KEY,
    secret     bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Alerts push to the user's devices unless turned off per alert.
ALTER TABLE alerts ADD COLUMN push boolean NOT NULL DEFAULT true;
