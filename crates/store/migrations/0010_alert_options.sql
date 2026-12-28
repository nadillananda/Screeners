-- Alert options (PRD 0.4 B4): fire once and then pause, and an optional end
-- date. `paused_reason` says why the engine paused an alert, so the app can
-- show "fired" or "ended" instead of a plain "paused".
ALTER TABLE alerts
    ADD COLUMN once          boolean NOT NULL DEFAULT false,
    ADD COLUMN ends_at       timestamptz,
    ADD COLUMN paused_reason text CHECK (paused_reason IN ('fired', 'ended'));
