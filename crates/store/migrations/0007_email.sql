-- Email sign-in: an address the user has proven they own, and one-time
-- links and codes sent to it.

ALTER TABLE users ADD COLUMN email text CHECK (email IS NULL OR char_length(email) <= 254);
ALTER TABLE users ADD COLUMN email_verified_at timestamptz;
CREATE UNIQUE INDEX users_email_idx ON users (email) WHERE email IS NOT NULL;

CREATE TABLE email_tokens (
    -- SHA-256 of the token in the link; the token itself is never stored.
    token_hash bytea PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    purpose    text NOT NULL CHECK (purpose IN ('signin', 'verify')),
    email      text NOT NULL,
    -- SHA-256 of the token hash and the 6-digit code typed instead of the link.
    code_hash  bytea NOT NULL,
    attempts   integer NOT NULL DEFAULT 0,
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX email_tokens_email_idx ON email_tokens (email, purpose, created_at DESC);
CREATE INDEX email_tokens_user_idx ON email_tokens (user_id);
