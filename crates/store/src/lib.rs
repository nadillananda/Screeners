//! PostgreSQL access for Screeners.
//!
//! All SQL lives in this crate. Queries use runtime-checked `sqlx::query`
//! calls so the workspace builds without a live database.

mod accounts;
mod alerts;
mod candles;
mod email;
mod open_interest;
mod outside;
mod push;
mod screens;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

pub use accounts::{MAX_USER_KEYS, StoredPasskey, User};
pub use alerts::{
    Alert, AlertEventRow, AlertPatch, MAX_ALERTS, MAX_WEBHOOK_FAILURES, NewAlertEvent,
};
pub use email::{EmailPurpose, MAX_CODE_ATTEMPTS, UsedToken};
pub use push::{MAX_PUSH_DEVICES, MAX_PUSH_FAILURES, PushSubscription};
pub use screens::SavedScreen;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database: {0}")]
    Db(#[from] sqlx::Error),
    #[error("migration: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("stored screen is not valid: {0}")]
    Corrupt(#[from] serde_json::Error),
    #[error("could not find a free slug")]
    SlugExhausted,
}

#[derive(Clone)]
pub struct Store {
    pool: PgPool,
}

impl Store {
    pub async fn connect(url: &str) -> Result<Self, StoreError> {
        let pool = PgPoolOptions::new().max_connections(10).connect(url).await?;
        Ok(Self { pool })
    }

    /// Applies migrations embedded at compile time from `migrations/`.
    pub async fn migrate(&self) -> Result<(), StoreError> {
        sqlx::migrate!("./migrations").run(&self.pool).await?;
        Ok(())
    }

    pub async fn ping(&self) -> bool {
        sqlx::query("SELECT 1").execute(&self.pool).await.is_ok()
    }
}
