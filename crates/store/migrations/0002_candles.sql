-- Candle history. Needs the TimescaleDB extension (see docs/adr/0003).

CREATE EXTENSION IF NOT EXISTS timescaledb;

CREATE TABLE candles_1m (
    pair_id   text             NOT NULL,
    open_time timestamptz      NOT NULL,
    open      double precision NOT NULL,
    high      double precision NOT NULL,
    low       double precision NOT NULL,
    close     double precision NOT NULL,
    volume    double precision NOT NULL,
    PRIMARY KEY (pair_id, open_time)
);

SELECT create_hypertable('candles_1m', by_range('open_time', INTERVAL '1 day'));

ALTER TABLE candles_1m SET (
    timescaledb.compress,
    timescaledb.compress_segmentby = 'pair_id',
    timescaledb.compress_orderby = 'open_time DESC'
);

SELECT add_compression_policy('candles_1m', INTERVAL '2 days');
SELECT add_retention_policy('candles_1m', INTERVAL '30 days');
