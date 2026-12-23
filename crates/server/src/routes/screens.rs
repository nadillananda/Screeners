use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use screeners_core::Screen;
use screeners_store::SavedScreen;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;

use crate::app::AppState;
use crate::auth::MaybeUser;
use crate::error::ApiError;

const MAX_NAME_CHARS: usize = 80;
const MAX_LAYOUT_BYTES: usize = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateScreen {
    name: String,
    screen: Screen,
    /// Column order and widths. Opaque to the server, size-limited.
    #[serde(default)]
    layout: Option<Value>,
}

#[derive(Serialize)]
pub struct ScreenOut {
    slug: String,
    name: String,
    screen: Screen,
    layout: Option<Value>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl From<SavedScreen> for ScreenOut {
    fn from(s: SavedScreen) -> Self {
        Self {
            slug: s.slug,
            name: s.name,
            screen: s.screen,
            layout: s.layout,
            created_at: s.created_at,
        }
    }
}

/// Saves a screen. Signed-in users own what they save and see it under
/// "My screens"; anyone can open it by its link.
pub async fn create(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    Json(body): Json<CreateScreen>,
) -> Result<(StatusCode, Json<ScreenOut>), ApiError> {
    let store = state.store.as_ref().ok_or(ApiError::Unavailable("saving screens"))?;
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(ApiError::BadRequest(format!("name must be 1 to {MAX_NAME_CHARS} characters")));
    }
    body.screen.validate().map_err(|e| ApiError::BadRequest(e.to_string()))?;
    let layout = body.layout.filter(|l| !l.is_null());
    if layout
        .as_ref()
        .is_some_and(|l| serde_json::to_vec(l).map_or(true, |b| b.len() > MAX_LAYOUT_BYTES))
    {
        return Err(ApiError::BadRequest("layout is too large".into()));
    }
    let saved =
        store.create_screen(name, &body.screen, layout.as_ref(), user.map(|u| u.id)).await?;
    Ok((StatusCode::CREATED, Json(saved.into())))
}

pub async fn get(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<ScreenOut>, ApiError> {
    // Reject anything that cannot be a slug before touching the database.
    if slug.len() != 8 || !slug.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::NotFound);
    }
    let store = state.store.as_ref().ok_or(ApiError::Unavailable("saved screens"))?;
    store.screen_by_slug(&slug).await?.map(|s| Json(s.into())).ok_or(ApiError::NotFound)
}
