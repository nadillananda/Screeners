use screeners_core::Screen;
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
    pub created_at: OffsetDateTime,
}

impl Store {
    /// Saves a screen and returns it with a fresh share slug. The caller must
    /// validate `screen` first.
    pub async fn create_screen(
        &self,
        name: &str,
        screen: &Screen,
        owner: Option<Uuid>,
    ) -> Result<SavedScreen, StoreError> {
        let definition = serde_json::to_value(screen)?;
        for _ in 0..SLUG_ATTEMPTS {
            let id = Uuid::new_v4();
            let slug = new_slug();
            let inserted = sqlx::query(
                "INSERT INTO screens (id, slug, name, definition, owner_id)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (slug) DO NOTHING
                 RETURNING created_at",
            )
            .bind(id)
            .bind(&slug)
            .bind(name)
            .bind(&definition)
            .bind(owner)
            .fetch_optional(&self.pool)
            .await?;

            if let Some(row) = inserted {
                return Ok(SavedScreen {
                    id,
                    slug,
                    name: name.to_string(),
                    screen: screen.clone(),
                    created_at: row.try_get("created_at")?,
                });
            }
        }
        Err(StoreError::SlugExhausted)
    }

    pub async fn screen_by_slug(&self, slug: &str) -> Result<Option<SavedScreen>, StoreError> {
        let row = sqlx::query(
            "SELECT id, slug, name, definition, created_at FROM screens WHERE slug = $1",
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await?;

        row.map(|r| {
            Ok(SavedScreen {
                id: r.try_get("id")?,
                slug: r.try_get("slug")?,
                name: r.try_get("name")?,
                screen: serde_json::from_value(r.try_get("definition")?)?,
                created_at: r.try_get("created_at")?,
            })
        })
        .transpose()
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
