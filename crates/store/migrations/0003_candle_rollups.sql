-- Hourly and daily candles rolled up from the 1-minute table. Continuous
-- aggregates keep them current; `materialized_only = false` also serves the
-- bucket that is still open.
--
-- Both refresh windows must stay well inside the 30-day retention of
-- candles_1m. Refreshing a range whose raw rows were already dropped would
-- delete those buckets from the rollup, and the rollups are meant to keep
-- history for good.

CREATE MATERIALIZED VIEW candles_1h
WITH (timescaledb.continuous, timescaledb.materialized_only = false) AS
SELECT
    pair_id,
    time_bucket(INTERVAL '1 hour', open_time) AS open_time,
    first(open, open_time) AS open,
    max(high) AS high,
    min(low) AS low,
    last(close, open_time) AS close,
    sum(volume) AS volume
FROM candles_1m
GROUP BY pair_id, time_bucket(INTERVAL '1 hour', open_time)
WITH NO DATA;

SELECT add_continuous_aggregate_policy('candles_1h',
    start_offset => INTERVAL '3 days',
    end_offset => INTERVAL '1 minute',
    schedule_interval => INTERVAL '1 minute');

CREATE MATERIALIZED VIEW candles_1d
WITH (timescaledb.continuous, timescaledb.materialized_only = false) AS
SELECT
    pair_id,
    time_bucket(INTERVAL '1 day', open_time) AS open_time,
    first(open, open_time) AS open,
    max(high) AS high,
    min(low) AS low,
    last(close, open_time) AS close,
    sum(volume) AS volume
FROM candles_1m
GROUP BY pair_id, time_bucket(INTERVAL '1 day', open_time)
WITH NO DATA;

SELECT add_continuous_aggregate_policy('candles_1d',
    start_offset => INTERVAL '3 days',
    end_offset => INTERVAL '1 minute',
    schedule_interval => INTERVAL '1 hour');
