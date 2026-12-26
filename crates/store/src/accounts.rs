//! Users, passkeys, sessions and per-user data.

use serde_json::Value;
use sqlx::Row as _;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{Store, StoreError};

/// Most documents one user can keep in `user_data`.
pub const MAX_USER_KEYS: i64 = 500;

#[derive(Debug, Clone)]
pub struct User {
    pub id: Uuid,
    pub display_name: String,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct StoredPasskey {
    pub id: Uuid,
    pub credential_id: Vec<u8>,
    pub passkey: Value,
    pub name: String,
    pub created_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
}

pub(crate) fn user(row: &sqlx::postgres::PgRow) -> Result<User, sqlx::Error> {
    Ok(User {
        id: row.try_get("id")?,
        display_name: row.try_get("display_name")?,
        created_at: row.try_get("created_at")?,
    })
}

impl Store {
    /// Creates a user and their first passkey in one transaction.
    pub async fn create_user_with_passkey(
        &self,
        user_id: Uuid,
        display_name: &str,
        passkey: (Uuid, &[u8], &Value, &str),
    ) -> Result<User, StoreError> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "INSERT INTO users (id, display_name, last_login_at) VALUES ($1, $2, now())
             RETURNING id, display_name, created_at",
        )
        .bind(user_id)
        .bind(display_name)
        .fetch_one(&mut *tx)
        .await?;
        let (id, cred_id, json, name) = passkey;
        sqlx::query("INSERT INTO passkeys (id, user_id, credential_id, passkey, name) VALUES ($1, $2, $3, $4, $5)")
            .bind(id)
            .bind(user_id)
            .bind(cred_id)
            .bind(json)
            .bind(name)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(user(&row)?)
    }

    pub async fn user(&self, user_id: Uuid) -> Result<Option<User>, StoreError> {
        let row = sqlx::query("SELECT id, display_name, created_at FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.as_ref().map(user).transpose()?)
    }

    pub async fn rename_user(&self, user_id: Uuid, display_name: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE users SET display_name = $2 WHERE id = $1")
            .bind(user_id)
            .bind(display_name)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Deletes the user and, through foreign keys, everything they own.
    pub async fn delete_user(&self, user_id: Uuid) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM users WHERE id = $1").bind(user_id).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn add_passkey(
        &self,
        user_id: Uuid,
        id: Uuid,
        credential_id: &[u8],
        passkey: &Value,
        name: &str,
    ) -> Result<(), StoreError> {
        sqlx::query("INSERT INTO passkeys (id, user_id, credential_id, passkey, name) VALUES ($1, $2, $3, $4, $5)")
            .bind(id)
            .bind(user_id)
            .bind(credential_id)
            .bind(passkey)
            .bind(name)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn passkeys(&self, user_id: Uuid) -> Result<Vec<StoredPasskey>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, credential_id, passkey, name, created_at, last_used_at
             FROM passkeys WHERE user_id = $1 ORDER BY created_at",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(StoredPasskey {
                    id: r.try_get("id")?,
                    credential_id: r.try_get("credential_id")?,
                    passkey: r.try_get("passkey")?,
                    name: r.try_get("name")?,
                    created_at: r.try_get("created_at")?,
                    last_used_at: r.try_get("last_used_at")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// Saves a passkey after a sign-in (its signature counter may move).
    pub async fn touch_passkey(&self, id: Uuid, passkey: &Value) -> Result<(), StoreError> {
        sqlx::query("UPDATE passkeys SET passkey = $2, last_used_at = now() WHERE id = $1")
            .bind(id)
            .bind(passkey)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Removes a passkey unless it is the user's last one. Returns whether
    /// anything was deleted.
    pub async fn delete_passkey(&self, user_id: Uuid, id: Uuid) -> Result<bool, StoreError> {
        let done = sqlx::query(
            "DELETE FROM passkeys WHERE id = $1 AND user_id = $2
             AND (SELECT count(*) FROM passkeys WHERE user_id = $2) > 1",
        )
        .bind(id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn create_session(
        &self,
        token_hash: &[u8],
        user_id: Uuid,
        expires_at: OffsetDateTime,
        user_agent: Option<&str>,
    ) -> Result<(), StoreError> {
        sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at, user_agent) VALUES ($1, $2, $3, $4)")
            .bind(token_hash)
            .bind(user_id)
            .bind(expires_at)
            .bind(user_agent.map(|ua| ua.chars().take(300).collect::<String>()))
            .execute(&self.pool)
            .await?;
        sqlx::query("UPDATE users SET last_login_at = now() WHERE id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// The signed-in user for a session token hash, if the session is live.
    pub async fn session_user(&self, token_hash: &[u8]) -> Result<Option<User>, StoreError> {
        let row = sqlx::query(
            "SELECT u.id, u.display_name, u.created_at FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.expires_at > now()",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(user).transpose()?)
    }

    /// Moves a live session's expiry to `expires_at`, unless the session is
    /// older than `max_age_days`. Returns whether it was renewed.
    pub async fn renew_session(
        &self,
        token_hash: &[u8],
        expires_at: OffsetDateTime,
        max_age_days: i32,
    ) -> Result<bool, StoreError> {
        let done = sqlx::query(
            "UPDATE sessions SET expires_at = $2
             WHERE token_hash = $1 AND expires_at > now()
               AND created_at > now() - make_interval(days => $3)",
        )
        .bind(token_hash)
        .bind(expires_at)
        .bind(max_age_days)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn delete_session(&self, token_hash: &[u8]) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(token_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Signs the user out on every device.
    pub async fn delete_sessions_for(&self, user_id: Uuid) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_expired_sessions(&self) -> Result<u64, StoreError> {
        let done = sqlx::query("DELETE FROM sessions WHERE expires_at <= now()")
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected())
    }

    pub async fn user_data(&self, user_id: Uuid, key: &str) -> Result<Option<Value>, StoreError> {
        let row = sqlx::query("SELECT value FROM user_data WHERE user_id = $1 AND key = $2")
            .bind(user_id)
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.try_get("value")).transpose()?)
    }

    /// Stores a document. Returns `false` when the user is at the key limit.
    pub async fn put_user_data(
        &self,
        user_id: Uuid,
        key: &str,
        value: &Value,
    ) -> Result<bool, StoreError> {
        let done = sqlx::query(
            "INSERT INTO user_data (user_id, key, value) SELECT $1, $2, $3
             WHERE EXISTS (SELECT 1 FROM user_data WHERE user_id = $1 AND key = $2)
                OR (SELECT count(*) FROM user_data WHERE user_id = $1) < $4
             ON CONFLICT (user_id, key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
        )
        .bind(user_id)
        .bind(key)
        .bind(value)
        .bind(MAX_USER_KEYS)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn delete_user_data(&self, user_id: Uuid, key: &str) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM user_data WHERE user_id = $1 AND key = $2")
            .bind(user_id)
            .bind(key)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Keys starting with `prefix`, newest first.
    pub async fn user_data_keys(
        &self,
        user_id: Uuid,
        prefix: &str,
    ) -> Result<Vec<String>, StoreError> {
        let rows = sqlx::query(
            "SELECT key FROM user_data WHERE user_id = $1 AND starts_with(key, $2) ORDER BY updated_at DESC LIMIT 500",
        )
        .bind(user_id)
        .bind(prefix)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| r.try_get("key"))
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }
}
