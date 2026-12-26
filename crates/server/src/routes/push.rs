//! Web Push: the server's public key and the browsers a user turned
//! notifications on in.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum_extra::extract::cookie::CookieJar;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use screeners_store::{MAX_PUSH_DEVICES, PushSubscription, Store};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::{RequireUser, SESSION_COOKIE, clean_name, token_hash};
use crate::error::ApiError;
use crate::outbound;
use crate::push::{Notification, Push, valid_keys};

/// Longest push service URL we accept.
const MAX_ENDPOINT: usize = 2048;

fn parts(state: &AppState) -> Result<(&Store, &Arc<Push>), ApiError> {
    match (&state.store, &state.push) {
        (Some(store), Some(push)) => Ok((store, push)),
        _ => Err(ApiError::Unavailable("push")),
    }
}

#[derive(Serialize)]
pub struct KeyOut {
    /// VAPID public key, base64url, for `pushManager.subscribe`.
    public_key: String,
}

pub async fn key(State(state): State<AppState>) -> Result<Json<KeyOut>, ApiError> {
    let (_, push) = parts(&state)?;
    Ok(Json(KeyOut { public_key: push.vapid.public_key() }))
}

#[derive(Serialize)]
pub struct DeviceOut {
    id: Uuid,
    label: Option<String>,
    /// Turned on from the browser making this request.
    current: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    last_ok_at: Option<OffsetDateTime>,
}

impl DeviceOut {
    fn new(s: PushSubscription, session: Option<&[u8]>) -> Self {
        Self {
            current: session == Some(s.session_hash.as_slice()),
            id: s.id,
            label: s.label,
            created_at: s.created_at,
            last_ok_at: s.last_ok_at,
        }
    }
}

fn session_of(jar: &CookieJar) -> Option<Vec<u8>> {
    jar.get(SESSION_COOKIE).map(|c| token_hash(c.value()))
}

pub async fn list(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    jar: CookieJar,
) -> Result<Json<Vec<DeviceOut>>, ApiError> {
    let (store, _) = parts(&state)?;
    let session = session_of(&jar);
    let devices = store.push_subscriptions(user.id).await?;
    Ok(Json(devices.into_iter().map(|d| DeviceOut::new(d, session.as_deref())).collect()))
}

/// The browser's `PushSubscription.toJSON()`, plus a name for the device.
#[derive(Deserialize)]
pub struct SubscribeIn {
    endpoint: String,
    keys: KeysIn,
    label: Option<String>,
}

#[derive(Deserialize)]
pub struct KeysIn {
    p256dh: String,
    auth: String,
}

fn decode(b64: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(b64.trim().trim_end_matches('=')).ok()
}

/// Turns push on for this browser, for as long as this session lasts.
pub async fn add(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    jar: CookieJar,
    Json(body): Json<SubscribeIn>,
) -> Result<(StatusCode, Json<DeviceOut>), ApiError> {
    let (store, _) = parts(&state)?;
    let session = session_of(&jar).ok_or(ApiError::Unauthorized)?;
    outbound::validate_url(&body.endpoint, MAX_ENDPOINT)
        .map_err(|e| ApiError::BadRequest(format!("push endpoint: {e}")))?;
    let (Some(p256dh), Some(auth)) = (decode(&body.keys.p256dh), decode(&body.keys.auth)) else {
        return Err(ApiError::BadRequest("the browser's push keys are not base64url".into()));
    };
    if !valid_keys(&p256dh, &auth) {
        return Err(ApiError::BadRequest("the browser's push keys are not valid".into()));
    }
    let label = match body.label.as_deref().map(str::trim) {
        Some(l) if !l.is_empty() => Some(clean_name(l)?),
        _ => None,
    };
    let id = store
        .upsert_push_subscription(
            user.id,
            &session,
            &body.endpoint,
            &p256dh,
            &auth,
            label.as_deref(),
        )
        .await?
        .ok_or_else(|| {
            ApiError::Conflict(format!(
                "push can be on in up to {MAX_PUSH_DEVICES} browsers; remove one in Settings"
            ))
        })?;
    let device = store
        .push_subscriptions(user.id)
        .await?
        .into_iter()
        .find(|d| d.id == id)
        .ok_or(ApiError::Internal)?;
    Ok((StatusCode::CREATED, Json(DeviceOut::new(device, Some(&session)))))
}

#[derive(Deserialize)]
pub struct EndpointIn {
    endpoint: String,
}

/// Turns push off for one browser, named by its endpoint.
pub async fn remove_endpoint(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<EndpointIn>,
) -> Result<StatusCode, ApiError> {
    let (store, _) = parts(&state)?;
    store.delete_push_endpoint(user.id, &body.endpoint).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let (store, _) = parts(&state)?;
    if store.delete_push_subscription(user.id, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

#[derive(Serialize)]
pub struct TestOut {
    sent: usize,
    failed: usize,
}

/// Sends a test notification to every device of the user.
pub async fn test(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> Result<Json<TestOut>, ApiError> {
    let (store, push) = parts(&state)?;
    let at = OffsetDateTime::now_utc().unix_timestamp() * 1000;
    let note = Notification {
        title: "Screeners".into(),
        body: "Push notifications work on this device.".into(),
        tag: format!("test:{at}"),
        url: "/".into(),
        at,
    };
    let (sent, failed) = push.send_to_user(store, user.id, &note).await;
    Ok(Json(TestOut { sent, failed }))
}
