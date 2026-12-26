//! Web Push subscriptions and server-held keys.

use sqlx::Row as _;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{Store, StoreError};

/// Most browsers one user can turn push on in.
pub const MAX_PUSH_DEVICES: i64 = 10;
/// Consecutive failed deliveries before a subscription is dropped.
pub const MAX_PUSH_FAILURES: i32 = 10;

#[derive(Debug, Clone)]
pub struct PushSubscription {
    pub id: Uuid,
    pub user_id: Uuid,
    pub endpoint: String,
    pub p256dh: Vec<u8>,
    pub auth: Vec<u8>,
    pub label: Option<String>,
    pub created_at: OffsetDateTime,
    pub last_ok_at: Option<OffsetDateTime>,
}

fn subscription(r: &sqlx::postgres::PgRow) -> Result<PushSubscription, StoreError> {
    Ok(PushSubscription {
        id: r.try_get("id")?,
        user_id: r.try_get("user_id")?,
        endpoint: r.try_get("endpoint")?,
        p256dh: r.try_get("p256dh")?,
        auth: r.try_get("auth")?,
        label: r.try_get("label")?,
        created_at: r.try_get("created_at")?,
        last_ok_at: r.try_get("last_ok_at")?,
    })
}

const COLUMNS: &str = "id, user_id, endpoint, p256dh, auth, label, created_at, last_ok_at";

impl Store {
    /// Saves a browser's subscription for `user_id`. An endpoint already on
    /// file moves to this user, since a browser has one subscription and
    /// whoever signed in last owns it. Returns `None` when the user already
    /// has the maximum number of devices.
    pub async fn upsert_push_subscription(
        &self,
        user_id: Uuid,
        endpoint: &str,
        p256dh: &[u8],
        auth: &[u8],
        label: Option<&str>,
    ) -> Result<Option<Uuid>, StoreError> {
        let row = sqlx::query(
            "INSERT INTO push_subscriptions (id, user_id, endpoint, p256dh, auth, label)
             SELECT $1, $2, $3, $4, $5, $6
             WHERE EXISTS (SELECT 1 FROM push_subscriptions WHERE endpoint = $3 AND user_id = $2)
                OR (SELECT count(*) FROM push_subscriptions WHERE user_id = $2) < $7
             ON CONFLICT (endpoint) DO UPDATE
             SET user_id = EXCLUDED.user_id, p256dh = EXCLUDED.p256dh, auth = EXCLUDED.auth,
                 label = EXCLUDED.label, failures = 0
             RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(endpoint)
        .bind(p256dh)
        .bind(auth)
        .bind(label)
        .bind(MAX_PUSH_DEVICES)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| r.try_get("id")).transpose().map_err(Into::into)
    }

    pub async fn push_subscriptions(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PushSubscription>, StoreError> {
        let rows = sqlx::query(&format!(
            "SELECT {COLUMNS} FROM push_subscriptions WHERE user_id = $1 ORDER BY created_at"
        ))
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(subscription).collect()
    }

    pub async fn delete_push_subscription(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<bool, StoreError> {
        let done = sqlx::query("DELETE FROM push_subscriptions WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn delete_push_endpoint(
        &self,
        user_id: Uuid,
        endpoint: &str,
    ) -> Result<bool, StoreError> {
        let done =
            sqlx::query("DELETE FROM push_subscriptions WHERE endpoint = $1 AND user_id = $2")
                .bind(endpoint)
                .bind(user_id)
                .execute(&self.pool)
                .await?;
        Ok(done.rows_affected() > 0)
    }

    /// Removes every device of a user, e.g. after "sign out everywhere".
    pub async fn delete_push_for_user(&self, user_id: Uuid) -> Result<u64, StoreError> {
        let done = sqlx::query("DELETE FROM push_subscriptions WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected())
    }

    /// Records one delivery. A subscription the push service no longer
    /// knows (`gone`), or one that failed too often, is deleted.
    pub async fn record_push(&self, id: Uuid, ok: bool, gone: bool) -> Result<(), StoreError> {
        if gone {
            sqlx::query("DELETE FROM push_subscriptions WHERE id = $1")
                .bind(id)
                .execute(&self.pool)
                .await?;
            return Ok(());
        }
        sqlx::query(
            "UPDATE push_subscriptions SET
               failures = CASE WHEN $2 THEN 0 ELSE failures + 1 END,
               last_ok_at = CASE WHEN $2 THEN now() ELSE last_ok_at END
             WHERE id = $1",
        )
        .bind(id)
        .bind(ok)
        .execute(&self.pool)
        .await?;
        sqlx::query("DELETE FROM push_subscriptions WHERE id = $1 AND failures >= $2")
            .bind(id)
            .bind(MAX_PUSH_FAILURES)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// A key the server keeps between restarts. The first caller's
    /// `fresh` value wins if two servers start at once.
    pub async fn server_key(&self, name: &str, fresh: &[u8]) -> Result<Vec<u8>, StoreError> {
        sqlx::query(
            "INSERT INTO server_keys (name, secret) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(name)
        .bind(fresh)
        .execute(&self.pool)
        .await?;
        let row = sqlx::query("SELECT secret FROM server_keys WHERE name = $1")
            .bind(name)
            .fetch_one(&self.pool)
            .await?;
        Ok(row.try_get("secret")?)
    }
}
