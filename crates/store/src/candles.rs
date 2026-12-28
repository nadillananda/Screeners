//! Candle history: 1-minute bars written by the server, hourly and daily
//! bars rolled up by TimescaleDB.

use screeners_core::{Candle, Interval};
use sqlx::Row as _;
use time::OffsetDateTime;

use crate::{Store, StoreError};

impl Store {
    /// Inserts closed 1-minute candles. A bar that is already stored is
    /// replaced, so a late correction from the exchange wins.
    pub async fn insert_candles(&self, rows: &[(String, Candle)]) -> Result<u64, StoreError> {
        if rows.is_empty() {
            return Ok(0);
        }
        let mut ids = Vec::with_capacity(rows.len());
        let mut times = Vec::with_capacity(rows.len());
        let (mut open, mut high, mut low, mut close, mut volume) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (pair_id, c) in rows {
            let Some(t) = to_time(c.open_time) else { continue };
            ids.push(pair_id.as_str());
            times.push(t);
            open.push(c.open);
            high.push(c.high);
            low.push(c.low);
            close.push(c.close);
            volume.push(c.volume);
        }
        let done = sqlx::query(
            "INSERT INTO candles_1m (pair_id, open_time, open, high, low, close, volume)
             SELECT * FROM UNNEST($1::text[], $2::timestamptz[], $3::float8[], $4::float8[],
                                  $5::float8[], $6::float8[], $7::float8[])
             ON CONFLICT (pair_id, open_time) DO UPDATE
             SET open = EXCLUDED.open, high = EXCLUDED.high, low = EXCLUDED.low,
                 close = EXCLUDED.close, volume = EXCLUDED.volume",
        )
        .bind(&ids)
        .bind(&times)
        .bind(&open)
        .bind(&high)
        .bind(&low)
        .bind(&close)
        .bind(&volume)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }

    /// Up to `limit` stored candles, oldest first, ending at `end_ms`
    /// (inclusive) or now. Only 1m, 1h and 1d are stored; other timeframes
    /// return nothing.
    pub async fn candles(
        &self,
        pair_id: &str,
        interval: Interval,
        limit: u16,
        end_ms: Option<i64>,
    ) -> Result<Vec<Candle>, StoreError> {
        let table = match interval {
            Interval::M1 => "candles_1m",
            Interval::H1 => "candles_1h",
            Interval::D1 => "candles_1d",
            _ => return Ok(Vec::new()),
        };
        let end = end_ms.and_then(to_time).unwrap_or_else(OffsetDateTime::now_utc);
        // The table name comes from the match above, never from input.
        let sql = format!(
            "SELECT open_time, open, high, low, close, volume FROM {table}
             WHERE pair_id = $1 AND open_time <= $2
             ORDER BY open_time DESC LIMIT $3"
        );
        let rows = sqlx::query(&sql)
            .bind(pair_id)
            .bind(end)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        let mut out = rows
            .iter()
            .map(|r| {
                let t: OffsetDateTime = r.try_get("open_time")?;
                Ok(Candle {
                    open_time: i64::try_from(t.unix_timestamp_nanos() / 1_000_000)
                        .unwrap_or_default(),
                    open: r.try_get("open")?,
                    high: r.try_get("high")?,
                    low: r.try_get("low")?,
                    close: r.try_get("close")?,
                    volume: r.try_get("volume")?,
                    taker_buy_volume: None,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
        out.reverse();
        Ok(out)
    }
}

fn to_time(ms: i64) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_milliseconds() {
        let t = to_time(1_766_480_400_000).unwrap_or_else(|| panic!("time"));
        assert_eq!(t.unix_timestamp(), 1_766_480_400);
    }
}
