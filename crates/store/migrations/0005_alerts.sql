-- Alerts: notify a user when coins enter or leave one of their screens.

CREATE TABLE alerts (
    id             uuid PRIMARY KEY,
    user_id        uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    screen_id      uuid NOT NULL REFERENCES screens (id) ON DELETE CASCADE,
    on_enter       boolean NOT NULL DEFAULT true,
    on_leave       boolean NOT NULL DEFAULT false,
    active         boolean NOT NULL DEFAULT true,
    -- Optional webhook, signed with a per-alert secret.
    webhook_url    text CHECK (webhook_url IS NULL OR char_length(webhook_url) <= 500),
    webhook_secret text,
    -- Consecutive failed deliveries; delivery pauses at 10 until the user
    -- saves the webhook again.
    webhook_failures integer NOT NULL DEFAULT 0,
    webhook_error  text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, screen_id)
);
CREATE INDEX alerts_active_idx ON alerts (active) WHERE active;

CREATE TABLE alert_events (
    id         bigserial PRIMARY KEY,
    alert_id   uuid NOT NULL REFERENCES alerts (id) ON DELETE CASCADE,
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    pair_id    text NOT NULL,
    kind       text NOT NULL CHECK (kind IN ('enter', 'leave')),
    price      double precision NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX alert_events_user_idx ON alert_events (user_id, created_at DESC);
