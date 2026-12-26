//! Verified email addresses and one-time sign-in tokens.

use sqlx::Row as _;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::accounts::user;
use crate::{Store, StoreError, User};

/// Wrong codes allowed per token before it stops working.
pub const MAX_CODE_ATTEMPTS: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailPurpose {
    /// Sign in to the account that owns the address.
    SignIn,
    /// Prove the user owns an address before it is saved.
    Verify,
}

impl EmailPurpose {
    fn as_str(self) -> &'static str {
        match self {
            Self::SignIn => "signin",
            Self::Verify => "verify",
        }
    }
}

/// A token that was used: whose it is and for which address.
#[derive(Debug, Clone)]
pub struct UsedToken {
    pub user_id: Uuid,
    pub email: String,
}

impl Store {
    /// The account with this verified address, if any.
    pub async fn user_by_email(&self, email: &str) -> Result<Option<User>, StoreError> {
        let row = sqlx::query(
            "SELECT id, display_name, created_at FROM users
             WHERE email = $1 AND email_verified_at IS NOT NULL",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(user).transpose()?)
    }

    pub async fn user_email(&self, user_id: Uuid) -> Result<Option<String>, StoreError> {
        let row = sqlx::query("SELECT email FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.try_get("email")).transpose()?.flatten())
    }

    /// Tokens sent to an address for a purpose since `since`, for rate limits.
    pub async fn email_tokens_since(
        &self,
        email: &str,
        purpose: EmailPurpose,
        since: OffsetDateTime,
    ) -> Result<i64, StoreError> {
        let row = sqlx::query(
            "SELECT count(*) AS n FROM email_tokens WHERE email = $1 AND purpose = $2 AND created_at > $3",
        )
        .bind(email)
        .bind(purpose.as_str())
        .bind(since)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.try_get("n")?)
    }

    pub async fn create_email_token(
        &self,
        token_hash: &[u8],
        code_hash: &[u8],
        user_id: Uuid,
        purpose: EmailPurpose,
        email: &str,
        expires_at: OffsetDateTime,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO email_tokens (token_hash, user_id, purpose, email, code_hash, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(token_hash)
        .bind(user_id)
        .bind(purpose.as_str())
        .bind(email)
        .bind(code_hash)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Uses up the token from a link. `None` when it is unknown, expired,
    /// used already or meant for something else.
    pub async fn use_email_token(
        &self,
        token_hash: &[u8],
        purpose: EmailPurpose,
    ) -> Result<Option<UsedToken>, StoreError> {
        let row = sqlx::query(
            "DELETE FROM email_tokens WHERE token_hash = $1 AND purpose = $2 AND expires_at > now()
             RETURNING user_id, email",
        )
        .bind(token_hash)
        .bind(purpose.as_str())
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| Ok(UsedToken { user_id: r.try_get("user_id")?, email: r.try_get("email")? }))
            .transpose()
    }

    /// The newest live token for a code typed by hand: its hash, so the code
    /// can be checked against it. Optionally only for one user (address
    /// checks while signed in).
    pub async fn latest_email_token(
        &self,
        email: Option<&str>,
        user_id: Option<Uuid>,
        purpose: EmailPurpose,
    ) -> Result<Option<(Vec<u8>, Vec<u8>)>, StoreError> {
        let row = sqlx::query(
            "SELECT token_hash, code_hash FROM email_tokens
             WHERE purpose = $1 AND expires_at > now() AND attempts < $2
               AND ($3::text IS NULL OR email = $3) AND ($4::uuid IS NULL OR user_id = $4)
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(purpose.as_str())
        .bind(MAX_CODE_ATTEMPTS)
        .bind(email)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| Ok((r.try_get("token_hash")?, r.try_get("code_hash")?))).transpose()
    }

    /// Counts a wrong code against a token.
    pub async fn wrong_email_code(&self, token_hash: &[u8]) -> Result<(), StoreError> {
        sqlx::query("UPDATE email_tokens SET attempts = attempts + 1 WHERE token_hash = $1")
            .bind(token_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Saves a verified address. `false` when another account already has it.
    pub async fn set_user_email(&self, user_id: Uuid, email: &str) -> Result<bool, StoreError> {
        let done = sqlx::query(
            "UPDATE users SET email = $2, email_verified_at = now()
             WHERE id = $1 AND NOT EXISTS (SELECT 1 FROM users WHERE email = $2 AND id <> $1)",
        )
        .bind(user_id)
        .bind(email)
        .execute(&self.pool)
        .await;
        match done {
            Ok(done) => Ok(done.rows_affected() > 0),
            // A race with another account taking the same address.
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    pub async fn clear_user_email(&self, user_id: Uuid) -> Result<(), StoreError> {
        sqlx::query("UPDATE users SET email = NULL, email_verified_at = NULL WHERE id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM email_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_expired_email_tokens(&self) -> Result<u64, StoreError> {
        let done = sqlx::query("DELETE FROM email_tokens WHERE expires_at <= now()")
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected())
    }
}
