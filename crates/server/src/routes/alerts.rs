//! The signed-in user's alerts: create one from the current screen, pause
//! it, attach a webhook, read what fired.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use screeners_core::Screen;
use screeners_store::{Alert, AlertEventRow, AlertPatch, MAX_ALERTS, Store};
use serde::{Deserialize, Deserializer, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::alerts::Alerts;
use crate::app::AppState;
use crate::auth::{RequireUser, random_token};
use crate::error::ApiError;
use crate::webhooks;

fn parts(state: &AppState) -> Result<(&Store, &Alerts), ApiError> {
    match (&state.store, &state.alerts) {
        (Some(store), Some(alerts)) => Ok((store, alerts)),
        _ => Err(ApiError::Unavailable("alerts")),
    }
}

#[derive(Serialize)]
pub struct AlertOut {
    id: Uuid,
    screen_slug: String,
    screen_name: String,
    on_enter: bool,
    on_leave: bool,
    active: bool,
    /// Also sent with Web Push to the user's devices.
    push: bool,
    webhook_url: Option<String>,
    /// Shown to the owner so they can check signatures.
    webhook_secret: Option<String>,
    webhook_paused: bool,
    webhook_error: Option<String>,
    /// Pauses itself after the first check that finds something.
    once: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    ends_at: Option<OffsetDateTime>,
    /// Why it is paused when the engine paused it: `fired` or `ended`.
    paused_reason: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl From<Alert> for AlertOut {
    fn from(a: Alert) -> Self {
        Self {
            webhook_paused: a.webhook_paused(),
            id: a.id,
            screen_slug: a.screen_slug,
            screen_name: a.screen_name,
            on_enter: a.on_enter,
            on_leave: a.on_leave,
            active: a.active,
            push: a.push,
            webhook_url: a.webhook_url,
            webhook_secret: a.webhook_secret,
            webhook_error: a.webhook_error,
            once: a.once,
            ends_at: a.ends_at,
            paused_reason: a.paused_reason,
            created_at: a.created_at,
        }
    }
}

#[derive(Serialize)]
pub struct EventOut {
    id: i64,
    alert_id: Uuid,
    screen_name: String,
    pair_id: String,
    kind: String,
    price: f64,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl From<AlertEventRow> for EventOut {
    fn from(e: AlertEventRow) -> Self {
        Self {
            id: e.id,
            alert_id: e.alert_id,
            screen_name: e.screen_name,
            pair_id: e.pair_id,
            kind: e.kind,
            price: e.price,
            created_at: e.created_at,
        }
    }
}

pub async fn list(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> Result<Json<Vec<AlertOut>>, ApiError> {
    let (store, _) = parts(&state)?;
    Ok(Json(store.alerts_for(user.id).await?.into_iter().map(AlertOut::from).collect()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateAlert {
    name: String,
    screen: Screen,
    #[serde(default = "yes")]
    on_enter: bool,
    #[serde(default)]
    on_leave: bool,
    #[serde(default = "yes")]
    push: bool,
    #[serde(default)]
    once: bool,
    /// RFC 3339; must be in the future and within a year.
    #[serde(default)]
    ends_at: Option<String>,
}

fn yes() -> bool {
    true
}

/// Saves the screen as one of the user's screens and watches it.
pub async fn create(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<CreateAlert>,
) -> Result<(StatusCode, Json<AlertOut>), ApiError> {
    let (store, alerts) = parts(&state)?;
    let name = crate::routes::screens::clean_screen_name(&body.name)?;
    body.screen.validate().map_err(|e| ApiError::BadRequest(e.to_string()))?;
    if body.screen.conditions.is_empty() && body.screen.ids.is_empty() {
        return Err(ApiError::BadRequest(
            "add at least one filter so the alert knows what to look for".into(),
        ));
    }
    if !body.on_enter && !body.on_leave {
        return Err(ApiError::BadRequest("pick entering, leaving or both".into()));
    }
    let ends_at = body.ends_at.as_deref().map(end_date).transpose()?;
    if store.alerts_for(user.id).await?.len() >= usize::try_from(MAX_ALERTS).unwrap_or(20) {
        return Err(ApiError::Conflict(format!("you can have up to {MAX_ALERTS} alerts")));
    }
    let saved = store.create_screen(name, &body.screen, None, Some(user.id)).await?;
    let mut alert = store
        .upsert_alert(user.id, saved.id, body.on_enter, body.on_leave)
        .await?
        .ok_or_else(|| ApiError::Conflict(format!("you can have up to {MAX_ALERTS} alerts")))?;
    if !body.push || body.once || ends_at.is_some() {
        let patch = AlertPatch {
            push: Some(body.push),
            once: Some(body.once),
            ends_at: Some(ends_at),
            ..AlertPatch::default()
        };
        alert = store.update_alert(user.id, alert.id, patch).await?.ok_or(ApiError::Internal)?;
    }
    alerts.reload();
    Ok((StatusCode::CREATED, Json(alert.into())))
}

/// Reads an end date: RFC 3339, in the future, at most a year away.
fn end_date(s: &str) -> Result<OffsetDateTime, ApiError> {
    let at =
        OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).map_err(|_| {
            ApiError::BadRequest("ends_at must be a date and time like 2027-01-31T18:00:00Z".into())
        })?;
    let now = OffsetDateTime::now_utc();
    if at <= now {
        return Err(ApiError::BadRequest("the end date has passed; pick a later one".into()));
    }
    if at > now + time::Duration::days(366) {
        return Err(ApiError::BadRequest("the end date can be at most a year away".into()));
    }
    Ok(at)
}

/// `Some(None)` for an explicit `null`, `None` when the field is absent.
fn present<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateAlert {
    on_enter: Option<bool>,
    on_leave: Option<bool>,
    active: Option<bool>,
    push: Option<bool>,
    /// A URL sets the webhook (with a new secret); `null` or "" removes it.
    #[serde(default, deserialize_with = "present")]
    webhook_url: Option<Option<String>>,
    once: Option<bool>,
    /// RFC 3339 sets it; `null` removes it.
    #[serde(default, deserialize_with = "present")]
    ends_at: Option<Option<String>>,
}

pub async fn update(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateAlert>,
) -> Result<Json<AlertOut>, ApiError> {
    let (store, alerts) = parts(&state)?;
    let current = store.alert(user.id, id).await?.ok_or(ApiError::NotFound)?;
    let on_enter = body.on_enter.unwrap_or(current.on_enter);
    let on_leave = body.on_leave.unwrap_or(current.on_leave);
    if !on_enter && !on_leave {
        return Err(ApiError::BadRequest("pick entering, leaving or both".into()));
    }
    let webhook = match body.webhook_url {
        None => None,
        Some(None) => Some(None),
        Some(Some(url)) if url.trim().is_empty() => Some(None),
        Some(Some(url)) => {
            let url = webhooks::validate_url(url.trim()).map_err(ApiError::BadRequest)?;
            Some(Some((url.to_string(), random_token()?)))
        }
    };
    let ends_at = match body.ends_at {
        None => None,
        Some(None) => Some(None),
        Some(Some(s)) if s.trim().is_empty() => Some(None),
        Some(Some(s)) => Some(Some(end_date(s.trim())?)),
    };
    // Turning on an alert whose end date has passed would pause it again
    // at once, so ask for a new date instead.
    let ends = ends_at.unwrap_or(current.ends_at);
    if body.active == Some(true) && ends.is_some_and(|e| e <= OffsetDateTime::now_utc()) {
        return Err(ApiError::BadRequest(
            "this alert's end date has passed; pick a later one or remove it".into(),
        ));
    }
    let patch = AlertPatch {
        on_enter: body.on_enter,
        on_leave: body.on_leave,
        active: body.active,
        push: body.push,
        webhook,
        once: body.once,
        ends_at,
    };
    let alert = store.update_alert(user.id, id, patch).await?.ok_or(ApiError::NotFound)?;
    alerts.reload();
    Ok(Json(alert.into()))
}

pub async fn delete(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let (store, alerts) = parts(&state)?;
    if !store.delete_alert(user.id, id).await? {
        return Err(ApiError::NotFound);
    }
    alerts.reload();
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct EventsQuery {
    #[serde(default = "default_limit")]
    limit: i64,
}

fn default_limit() -> i64 {
    50
}

pub async fn events(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Query(q): Query<EventsQuery>,
) -> Result<Json<Vec<EventOut>>, ApiError> {
    let (store, _) = parts(&state)?;
    let limit = q.limit.clamp(1, 200);
    Ok(Json(store.alert_events(user.id, limit).await?.into_iter().map(EventOut::from).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webhook_field_tells_null_from_absent() {
        let absent: UpdateAlert =
            serde_json::from_str(r#"{"active":false}"#).unwrap_or_else(|e| panic!("{e}"));
        assert!(absent.webhook_url.is_none());
        let null: UpdateAlert =
            serde_json::from_str(r#"{"webhook_url":null}"#).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(null.webhook_url, Some(None));
        let set: UpdateAlert = serde_json::from_str(r#"{"webhook_url":"https://h.example/x"}"#)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(set.webhook_url, Some(Some("https://h.example/x".to_string())));
    }
}
