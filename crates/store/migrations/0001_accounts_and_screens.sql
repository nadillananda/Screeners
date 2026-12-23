-- Users and saved screens. Plain PostgreSQL, no extensions needed.

CREATE TABLE users (
    id           uuid PRIMARY KEY,
    display_name text NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 64),
    email        text UNIQUE CHECK (email IS NULL OR char_length(email) <= 254),
    created_at   timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE screens (
    id         uuid PRIMARY KEY,
    -- Short public id used in share links.
    slug       text NOT NULL UNIQUE CHECK (slug ~ '^[A-Za-z0-9]{8}$'),
    name       text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    -- Serialized screeners_core::Screen. Validated by the server before insert.
    definition jsonb NOT NULL,
    owner_id   uuid REFERENCES users (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX screens_owner_idx ON screens (owner_id) WHERE owner_id IS NOT NULL;
