use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// Errors returned by REST handlers. Internal details are logged, never sent
/// to the client.
#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict(String),
    RateLimited,
    Unavailable(&'static str),
    /// The market data source failed or timed out.
    Upstream,
    Internal,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::BadRequest(msg) => (StatusCode::BAD_REQUEST, "bad_request", msg),
            Self::Unauthorized => {
                (StatusCode::UNAUTHORIZED, "unauthorized", "please sign in".into())
            }
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden", "not allowed".into()),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "not found".into()),
            Self::Conflict(msg) => (StatusCode::CONFLICT, "conflict", msg),
            Self::RateLimited => {
                (StatusCode::TOO_MANY_REQUESTS, "rate_limited", "slow down".into())
            }
            Self::Unavailable(what) => {
                (StatusCode::SERVICE_UNAVAILABLE, "unavailable", format!("{what} is not available"))
            }
            Self::Upstream => (
                StatusCode::BAD_GATEWAY,
                "upstream",
                "the market data source did not answer, try again shortly".into(),
            ),
            Self::Internal => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal", "something went wrong".into())
            }
        };
        (status, Json(json!({ "error": { "code": code, "message": message } }))).into_response()
    }
}

impl From<screeners_store::StoreError> for ApiError {
    fn from(err: screeners_store::StoreError) -> Self {
        tracing::error!(%err, "store error");
        Self::Internal
    }
}
