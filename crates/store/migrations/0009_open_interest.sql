-- Open interest by futures exchange and coin, every 5 minutes, for the
-- 24h change after a restart and for history charts. Kept 30 days.
CREATE TABLE open_interest (
    venue text             NOT NULL,
    base  text             NOT NULL,
    at    timestamptz      NOT NULL,
    usd   double precision NOT NULL,
    PRIMARY KEY (base, venue, at)
);

SELECT create_hypertable('open_interest', by_range('at', INTERVAL '1 day'));

ALTER TABLE open_interest SET (
    timescaledb.compress,
    timescaledb.compress_segmentby = 'base, venue',
    timescaledb.compress_orderby = 'at DESC'
);

SELECT add_compression_policy('open_interest', INTERVAL '2 days');
SELECT add_retention_policy('open_interest', INTERVAL '30 days');
