use axum::Json;
use axum::extract::{Query, State};
use screeners_core::{Candle, Interval};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::error::ApiError;

const DEFAULT_LIMIT: u16 = 500;
const MAX_LIMIT: u16 = 1000;

#[derive(Deserialize)]
pub struct CandleQuery {
    pair: String,
    interval: String,
    limit: Option<u16>,
    /// Last bar open time to include, Unix ms. Used to page back in history.
    end: Option<i64>,
}

#[derive(Serialize)]
pub struct CandlesOut {
    pair_id: String,
    interval: Interval,
    candles: Vec<Candle>,
}

pub async fn list(
    State(state): State<AppState>,
    Query(q): Query<CandleQuery>,
) -> Result<Json<CandlesOut>, ApiError> {
    let service = state.candles.as_ref().ok_or(ApiError::Unavailable("chart data"))?;
    let interval: Interval = q.interval.parse().map_err(ApiError::BadRequest)?;
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(ApiError::BadRequest(format!("limit must be between 1 and {MAX_LIMIT}")));
    }
    if q.end.is_some_and(|end| end < 0) {
        return Err(ApiError::BadRequest("end must be a positive timestamp".into()));
    }
    let native = state.snapshots.borrow().pairs.get(&q.pair).map(|p| p.native.clone());
    let native = native.ok_or(ApiError::NotFound)?;

    let candles = service.candles(&native, interval, limit, q.end).await.map_err(|err| {
        tracing::warn!(err = %screeners_feeds::ErrorChain(&err), pair = %q.pair, "candle fetch failed");
        ApiError::Upstream
    })?;
    Ok(Json(CandlesOut { pair_id: q.pair, interval, candles: candles.to_vec() }))
}
