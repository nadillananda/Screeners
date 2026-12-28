//! Futures numbers: the whole board, and one coin's open interest history.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use screeners_core::{FuturesBoard, perp_base};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::error::ApiError;

pub async fn board(State(state): State<AppState>) -> Result<Json<Arc<FuturesBoard>>, ApiError> {
    let board = state.futures.as_ref().ok_or(ApiError::Unavailable("futures data"))?;
    Ok(Json(board.borrow().clone()))
}

#[derive(Deserialize)]
pub struct HistoryQuery {
    #[serde(default = "default_days")]
    days: i64,
}

fn default_days() -> i64 {
    7
}

#[derive(Serialize)]
pub struct History {
    base: String,
    /// `[Unix milliseconds, US dollars]`, oldest first.
    points: Vec<(i64, f64)>,
}

pub async fn open_interest(
    State(state): State<AppState>,
    Path(base): Path<String>,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<History>, ApiError> {
    let store = state.store.as_ref().ok_or(ApiError::Unavailable("open interest history"))?;
    if !(1..=30).contains(&q.days) {
        return Err(ApiError::BadRequest("days must be between 1 and 30".into()));
    }
    let base = perp_base(&base);
    if base.is_empty() || base.len() > 20 || !base.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::NotFound);
    }
    let since = (time::OffsetDateTime::now_utc().unix_timestamp() - q.days * 86_400) * 1000;
    let points = store.open_interest_history(&base, since).await?;
    Ok(Json(History { base, points }))
}
