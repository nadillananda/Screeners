-- The last good numbers from outside sources (CoinGecko market caps and
-- global numbers, the Fear & Greed Index), so a restart can show them at
-- once instead of waiting for, or being refused by, the source.
CREATE TABLE outside_data (
    key        text PRIMARY KEY,
    value      jsonb NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);
