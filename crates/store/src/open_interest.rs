//! Open interest samples from the futures exchanges.

use screeners_core::{OiSample, PerpVenue};
use sqlx::Row;
use time::OffsetDateTime;

use crate::{Store, StoreError};

fn to_time(ms: i64) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()
}

fn to_ms(t: OffsetDateTime) -> i64 {
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or_default()
}

impl Store {
    pub async fn save_open_interest(&self, samples: &[OiSample]) -> Result<u64, StoreError> {
        let (mut venues, mut bases, mut times, mut usd) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for s in samples {
            let Some(t) = to_time(s.at) else { continue };
            venues.push(s.venue.as_str());
            bases.push(s.base.as_str());
            times.push(t);
            usd.push(s.usd);
        }
        let done = sqlx::query(
            "INSERT INTO open_interest (venue, base, at, usd)
             SELECT * FROM UNNEST($1::text[], $2::text[], $3::timestamptz[], $4::float8[])
             ON CONFLICT (base, venue, at) DO UPDATE SET usd = EXCLUDED.usd",
        )
        .bind(&venues)
        .bind(&bases)
        .bind(&times)
        .bind(&usd)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }

    /// Every sample since `since` (Unix milliseconds), oldest first.
    pub async fn open_interest_since(&self, since: i64) -> Result<Vec<OiSample>, StoreError> {
        let Some(since) = to_time(since) else { return Ok(Vec::new()) };
        let rows = sqlx::query(
            "SELECT venue, base, at, usd FROM open_interest WHERE at >= $1 ORDER BY at",
        )
        .bind(since)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let venue: String = r.try_get("venue")?;
            let Ok(venue) = venue.parse::<PerpVenue>() else { continue };
            out.push(OiSample {
                venue,
                base: r.try_get("base")?,
                at: to_ms(r.try_get("at")?),
                usd: r.try_get("usd")?,
            });
        }
        Ok(out)
    }

    /// One coin's open interest added up over exchanges, per sample time,
    /// since `since`. Times where an exchange is missing are left out so
    /// the line does not dip.
    pub async fn open_interest_history(
        &self,
        base: &str,
        since: i64,
    ) -> Result<Vec<(i64, f64)>, StoreError> {
        let Some(since) = to_time(since) else { return Ok(Vec::new()) };
        let rows = sqlx::query(
            "WITH s AS (SELECT at, venue, usd FROM open_interest WHERE base = $1 AND at >= $2),
                  v AS (SELECT count(DISTINCT venue) AS n FROM s)
             SELECT at, sum(usd) AS usd FROM s GROUP BY at
             HAVING count(*) = (SELECT n FROM v) ORDER BY at",
        )
        .bind(base)
        .bind(since)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(|r| Ok((to_ms(r.try_get("at")?), r.try_get("usd")?))).collect()
    }
}
