use screeners_core::Screen;
use serde_json::Value;
use sqlx::Row as _;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{Store, StoreError};

const SLUG_LEN: usize = 8;
const SLUG_ATTEMPTS: usize = 5;

#[derive(Debug, Clone)]
pub struct SavedScreen {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub screen: Screen,
    /// Column order and widths, as the client sent them.
    pub layout: Option<Value>,
    pub owner_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
}

const COLUMNS: &str = "id, slug, name, definition, layout, owner_id, created_at";

fn saved(r: &sqlx::postgres::PgRow) -> Result<SavedScreen, StoreError> {
    Ok(SavedScreen {
        id: r.try_get("id")?,
        slug: r.try_get("slug")?,
        name: r.try_get("name")?,
        screen: serde_json::from_value(r.try_get("definition")?)?,
        layout: r.try_get("layout")?,
        owner_id: r.try_get("owner_id")?,
        created_at: r.try_get("created_at")?,
    })
}

impl Store {
    /// Saves a screen and returns it with a fresh share slug. The caller must
    /// validate `screen` and bound `layout` first.
    pub async fn create_screen(
        &self,
        name: &str,
        screen: &Screen,
        layout: Option<&Value>,
        owner: Option<Uuid>,
    ) -> Result<SavedScreen, StoreError> {
        let definition = serde_json::to_value(screen)?;
        for _ in 0..SLUG_ATTEMPTS {
            let row = sqlx::query(&format!(
                "INSERT INTO screens (id, slug, name, definition, layout, owner_id)
                 VALUES ($1, $2, $3, $4, $5, $6)
                 ON CONFLICT (slug) DO NOTHING
                 RETURNING {COLUMNS}"
            ))
            .bind(Uuid::new_v4())
            .bind(new_slug())
            .bind(name)
            .bind(&definition)
            .bind(layout)
            .bind(owner)
            .fetch_optional(&self.pool)
            .await?;
            if let Some(row) = row {
                return saved(&row);
            }
        }
        Err(StoreError::SlugExhausted)
    }

    pub async fn screen_by_slug(&self, slug: &str) -> Result<Option<SavedScreen>, StoreError> {
        let row = sqlx::query(&format!("SELECT {COLUMNS} FROM screens WHERE slug = $1"))
            .bind(slug)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(saved).transpose()
    }

    pub async fn screen_by_id(&self, id: Uuid) -> Result<Option<SavedScreen>, StoreError> {
        let row = sqlx::query(&format!("SELECT {COLUMNS} FROM screens WHERE id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(saved).transpose()
    }

    /// A user's saved screens, newest first.
    pub async fn screens_by_owner(&self, owner: Uuid) -> Result<Vec<SavedScreen>, StoreError> {
        let rows = sqlx::query(&format!(
            "SELECT {COLUMNS} FROM screens WHERE owner_id = $1 ORDER BY created_at DESC LIMIT 200"
        ))
        .bind(owner)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(saved).collect()
    }

    /// Deletes one of the user's screens. Returns whether it existed.
    pub async fn delete_screen(&self, owner: Uuid, slug: &str) -> Result<bool, StoreError> {
        let done = sqlx::query("DELETE FROM screens WHERE owner_id = $1 AND slug = $2")
            .bind(owner)
            .bind(slug)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}

fn new_slug() -> String {
    std::iter::repeat_with(fastrand::alphanumeric).take(SLUG_LEN).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_matches_db_check() {
        let slug = new_slug();
        assert_eq!(slug.len(), SLUG_LEN);
        assert!(slug.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
