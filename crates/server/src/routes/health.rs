use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::app::AppState;

pub async fn live() -> &'static str {
    "ok"
}

/// Ready when at least one feed is connected and, if a database is
/// configured, it answers.
pub async fn ready(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    let (seq, feeds) = {
        let snap = state.snapshots.borrow();
        (snap.seq, snap.connected.clone())
    };
    let database = match &state.store {
        Some(store) => Some(store.ping().await),
        None => None,
    };
    let ok = !feeds.is_empty() && database != Some(false);
    let status = if ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
    (status, Json(json!({ "ready": ok, "feeds": feeds, "database": database, "seq": seq })))
}
