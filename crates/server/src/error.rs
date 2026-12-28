use axum::Json;
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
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

/// For the API router: gives every error it answers the same JSON shape as
/// [`ApiError`]. Axum answers bad JSON, bad query strings and wrong methods
/// in plain text, and unknown paths with an empty 404. It runs inside the
/// compression layer so it reads plain bodies, and needs no path check: in
/// a nested router the path no longer starts with `/api`.
pub async fn api_json_errors(req: Request, next: Next) -> Response {
    as_json(next.run(req).await).await
}

/// For the whole app: the same for `/api` paths answered outside the API
/// router, such as a body over the size limit (413), a timeout (408) or a
/// path under `/api` that is not `/api/v1`.
pub async fn json_errors(req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/");
    let res = next.run(req).await;
    if api { as_json(res).await } else { res }
}

async fn as_json(res: Response) -> Response {
    let status = res.status();
    if !(status.is_client_error() || status.is_server_error()) {
        return res;
    }
    let is_json = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    // A compressed body cannot be read as text. Only API answers get
    // compressed, and `api_json_errors` already handled those.
    if is_json || res.headers().contains_key(header::CONTENT_ENCODING) {
        return res;
    }
    let (parts, body) = res.into_parts();
    let text = axum::body::to_bytes(body, 4096)
        .await
        .map(|b| String::from_utf8_lossy(&b).trim().to_string())
        .unwrap_or_default();
    let code = match status {
        StatusCode::NOT_FOUND => "not_found",
        StatusCode::METHOD_NOT_ALLOWED => "method_not_allowed",
        StatusCode::PAYLOAD_TOO_LARGE => "too_large",
        StatusCode::UNSUPPORTED_MEDIA_TYPE => "unsupported_media_type",
        StatusCode::REQUEST_TIMEOUT => "timeout",
        s if s.is_server_error() => "internal",
        _ => "bad_request",
    };
    // Server errors keep their details in the logs, as with `ApiError`.
    let message = if status.is_server_error() {
        "something went wrong".to_string()
    } else if text.is_empty() {
        status.canonical_reason().unwrap_or("request failed").to_ascii_lowercase()
    } else {
        text
    };
    let mut out =
        (status, Json(json!({ "error": { "code": code, "message": message } }))).into_response();
    for (name, value) in &parts.headers {
        if name != header::CONTENT_TYPE
            && name != header::CONTENT_LENGTH
            && name != header::CONTENT_ENCODING
        {
            out.headers_mut().append(name.clone(), value.clone());
        }
    }
    out
}

impl From<screeners_store::StoreError> for ApiError {
    fn from(err: screeners_store::StoreError) -> Self {
        tracing::error!(%err, "store error");
        Self::Internal
    }
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::routing::post;
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    async fn echo(Json(v): Json<Value>) -> Json<Value> {
        Json(v)
    }

    async fn call(method: &str, uri: &str, body: &'static str) -> (StatusCode, Value, String) {
        let app = Router::new()
            .route("/api/v1/echo", post(echo))
            .layer(axum::middleware::from_fn(json_errors));
        let req = axum::http::Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap_or_else(|e| panic!("{e}"));
        let res = app.oneshot(req).await.unwrap_or_else(|e| match e {});
        let status = res.status();
        let allow = res
            .headers()
            .get(header::ALLOW)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let bytes = axum::body::to_bytes(res.into_body(), 4096).await.unwrap_or_default();
        (status, serde_json::from_slice(&bytes).unwrap_or_default(), allow)
    }

    #[tokio::test]
    async fn works_inside_a_nested_router() {
        let api = Router::new()
            .route("/echo", post(echo))
            .layer(axum::middleware::from_fn(api_json_errors));
        let app = Router::new().nest("/api/v1", api);
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/api/v1/echo")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{nope"))
            .unwrap_or_else(|e| panic!("{e}"));
        let res = app.oneshot(req).await.unwrap_or_else(|e| match e {});
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let bytes = axum::body::to_bytes(res.into_body(), 4096).await.unwrap_or_default();
        let body: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        assert_eq!(body["error"]["code"], "bad_request");
    }

    #[tokio::test]
    async fn compressed_answers_pass_through() {
        async fn gzipped() -> impl IntoResponse {
            (StatusCode::BAD_REQUEST, [(header::CONTENT_ENCODING, "gzip")], "\u{1f}\u{8b}binary")
        }
        let app = Router::new()
            .route("/api/v1/z", axum::routing::get(gzipped))
            .layer(axum::middleware::from_fn(json_errors));
        let req = axum::http::Request::builder()
            .uri("/api/v1/z")
            .body(Body::empty())
            .unwrap_or_else(|e| panic!("{e}"));
        let res = app.oneshot(req).await.unwrap_or_else(|e| match e {});
        assert_eq!(
            res.headers().get(header::CONTENT_ENCODING).map(|v| v.as_bytes()),
            Some(&b"gzip"[..])
        );
        let bytes = axum::body::to_bytes(res.into_body(), 4096).await.unwrap_or_default();
        assert!(bytes.ends_with(b"binary"), "the body is left alone");
    }

    #[tokio::test]
    async fn plain_rejections_become_json() {
        let (status, body, _) = call("POST", "/api/v1/echo", "{not json").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"]["code"], "bad_request");
        assert!(body["error"]["message"].as_str().is_some_and(|m| !m.is_empty()));

        let (status, body, _) = call("GET", "/api/v1/nope", "").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"]["code"], "not_found");

        let (status, body, allow) = call("GET", "/api/v1/echo", "").await;
        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(body["error"]["code"], "method_not_allowed");
        assert!(allow.contains("POST"), "the Allow header is kept: {allow}");

        let (status, body, _) = call("POST", "/api/v1/echo", r#"{"ok":true}"#).await;
        assert_eq!((status, body["ok"].as_bool()), (StatusCode::OK, Some(true)));
    }
}
