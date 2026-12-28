//! The last good numbers from outside sources, kept across restarts.

use serde_json::Value;
use sqlx::Row;
use time::OffsetDateTime;

use crate::{Store, StoreError};

impl Store {
    /// The value saved under `key` and when, if any.
    pub async fn outside_data(
        &self,
        key: &str,
    ) -> Result<Option<(Value, OffsetDateTime)>, StoreError> {
        let row = sqlx::query("SELECT value, updated_at FROM outside_data WHERE key = $1")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(match row {
            Some(r) => Some((r.try_get("value")?, r.try_get("updated_at")?)),
            None => None,
        })
    }

    pub async fn save_outside_data(&self, key: &str, value: &Value) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO outside_data (key, value, updated_at) VALUES ($1, $2, now()) \
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
        )
        .bind(key)
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
