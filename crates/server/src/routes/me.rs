//! The signed-in user's account, passkeys, synced data and saved screens.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum_extra::extract::cookie::CookieJar;
use screeners_store::{Store, User};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;
use webauthn_rs::prelude::{CreationChallengeResponse, RegisterPublicKeyCredential};

use crate::app::AppState;
use crate::auth::{
    Ceremony, MaybeUser, RequireUser, SESSION_COOKIE, SESSION_MAX_DAYS, clean_name, parse_passkey,
    session_expiry, token_hash,
};
use crate::error::ApiError;
use crate::routes::auth::{parts, require_discoverable, webauthn_failed};
use crate::routes::screens::ScreenOut;

/// Largest synced document. Drawings for one coin are the big ones.
const MAX_DOC_BYTES: usize = 48 * 1024;

#[derive(Serialize)]
pub struct PasskeyOut {
    id: Uuid,
    name: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    last_used_at: Option<OffsetDateTime>,
}

#[derive(Serialize)]
pub struct MeOut {
    id: Uuid,
    display_name: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    passkeys: Vec<PasskeyOut>,
    /// Verified address for email sign-in, if any.
    email: Option<String>,
}

pub(crate) async fn me_out(store: &Store, user: User) -> Result<MeOut, ApiError> {
    let passkeys = store
        .passkeys(user.id)
        .await?
        .into_iter()
        .map(|p| PasskeyOut {
            id: p.id,
            name: p.name,
            created_at: p.created_at,
            last_used_at: p.last_used_at,
        })
        .collect();
    Ok(MeOut {
        email: store.user_email(user.id).await?,
        id: user.id,
        display_name: user.display_name,
        created_at: user.created_at,
        passkeys,
    })
}

/// The app calls this on every load, so it also renews the session (and its
/// cookie) for another 30 days.
/// The signed-in user, or `null`. Unlike `GET /me` this answers 200 when
/// signed out, so the app can ask on every page load without logging an
/// error in the browser console for every visitor. Renews a sliding session
/// the same way, and answers 503 when accounts are off.
pub async fn session(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    jar: CookieJar,
) -> Result<(CookieJar, Json<Option<MeOut>>), ApiError> {
    parts(&state)?;
    let Some(user) = user else { return Ok((jar, Json(None))) };
    let (jar, Json(me)) = get(State(state), RequireUser(user), jar).await?;
    Ok((jar, Json(Some(me))))
}

pub async fn get(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    jar: CookieJar,
) -> Result<(CookieJar, Json<MeOut>), ApiError> {
    let (auth, store) = parts(&state)?;
    let mut jar = jar;
    if let Some(token) = jar.get(SESSION_COOKIE).map(|c| c.value().to_string())
        && store.renew_session(&token_hash(&token), session_expiry(), SESSION_MAX_DAYS).await?
    {
        jar = jar.add(auth.session_cookie(token));
    }
    Ok((jar, Json(me_out(store, user).await?)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    display_name: String,
}

pub async fn rename(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<Rename>,
) -> Result<Json<MeOut>, ApiError> {
    let (_, store) = parts(&state)?;
    let name = clean_name(&body.display_name)?;
    store.rename_user(user.id, &name).await?;
    Ok(Json(me_out(store, User { display_name: name, ..user }).await?))
}

pub async fn delete(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    jar: CookieJar,
) -> Result<(CookieJar, StatusCode), ApiError> {
    let (auth, store) = parts(&state)?;
    store.delete_user(user.id).await?;
    if let Some(alerts) = &state.alerts {
        alerts.reload();
    }
    Ok((jar.add(auth.expired(SESSION_COOKIE)), StatusCode::NO_CONTENT))
}

pub async fn sign_out_everywhere(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    jar: CookieJar,
) -> Result<(CookieJar, StatusCode), ApiError> {
    let (auth, store) = parts(&state)?;
    // Push subscriptions belong to sessions, so they go too.
    store.delete_sessions_for(user.id).await?;
    if let Some(token) = jar.get(SESSION_COOKIE) {
        store.delete_session(&token_hash(token.value())).await?;
    }
    Ok((jar.add(auth.expired(SESSION_COOKIE)), StatusCode::NO_CONTENT))
}

pub async fn passkey_start(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    jar: CookieJar,
) -> Result<(CookieJar, Json<CreationChallengeResponse>), ApiError> {
    let (auth, store) = parts(&state)?;
    let exclude: Vec<_> = store
        .passkeys(user.id)
        .await?
        .iter()
        .filter_map(parse_passkey)
        .map(|p| p.cred_id().clone())
        .collect();
    let (mut ccr, reg) = auth
        .webauthn
        .start_passkey_registration(user.id, &user.display_name, &user.display_name, Some(exclude))
        .map_err(webauthn_failed)?;
    require_discoverable(&mut ccr);
    let cookie = auth.begin(Ceremony::AddPasskey { user_id: user.id, state: reg })?;
    Ok((jar.add(cookie), Json(ccr)))
}

#[derive(Deserialize)]
pub struct PasskeyFinish {
    credential: RegisterPublicKeyCredential,
    #[serde(default)]
    name: Option<String>,
}

pub async fn passkey_finish(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    jar: CookieJar,
    Json(body): Json<PasskeyFinish>,
) -> Result<Json<MeOut>, ApiError> {
    let (auth, store) = parts(&state)?;
    let Some(Ceremony::AddPasskey { user_id, state: reg }) = auth.take(&jar) else {
        return Err(ApiError::BadRequest(
            "adding the passkey took too long, please start again".into(),
        ));
    };
    if user_id != user.id {
        return Err(ApiError::Forbidden);
    }
    let passkey = auth
        .webauthn
        .finish_passkey_registration(&body.credential, &reg)
        .map_err(webauthn_failed)?;
    let json = serde_json::to_value(&passkey).map_err(|_| ApiError::Internal)?;
    let name = clean_name(body.name.as_deref().unwrap_or("Passkey"))?;
    store.add_passkey(user.id, Uuid::new_v4(), passkey.cred_id().as_ref(), &json, &name).await?;
    Ok(Json(me_out(store, user).await?))
}

pub async fn passkey_delete(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
) -> Result<Json<MeOut>, ApiError> {
    let (_, store) = parts(&state)?;
    if !store.delete_passkey(user.id, id).await? {
        return Err(ApiError::Conflict("that is your only passkey, add another one first".into()));
    }
    Ok(Json(me_out(store, user).await?))
}

/// Keys look like `watchlist`, `chart.prefs` or `drawings:binance:BTC-USDT`.
fn check_key(key: &str) -> Result<(), ApiError> {
    let ok = (1..=120).contains(&key.len())
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b":._-".contains(&b));
    if ok { Ok(()) } else { Err(ApiError::BadRequest("bad key".into())) }
}

pub async fn data_get(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(key): Path<String>,
) -> Result<Json<Value>, ApiError> {
    check_key(&key)?;
    let (_, store) = parts(&state)?;
    store.user_data(user.id, &key).await?.map(Json).ok_or(ApiError::NotFound)
}

pub async fn data_put(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(key): Path<String>,
    Json(value): Json<Value>,
) -> Result<StatusCode, ApiError> {
    check_key(&key)?;
    let (_, store) = parts(&state)?;
    if serde_json::to_vec(&value).map_or(true, |b| b.len() > MAX_DOC_BYTES) {
        return Err(ApiError::BadRequest(format!(
            "documents are limited to {} KB",
            MAX_DOC_BYTES / 1024
        )));
    }
    if !store.put_user_data(user.id, &key, &value).await? {
        return Err(ApiError::Conflict("too many saved items; delete some first".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn data_delete(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(key): Path<String>,
) -> Result<StatusCode, ApiError> {
    check_key(&key)?;
    let (_, store) = parts(&state)?;
    store.delete_user_data(user.id, &key).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct KeysQuery {
    #[serde(default)]
    prefix: String,
}

pub async fn data_keys(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Query(q): Query<KeysQuery>,
) -> Result<Json<Vec<String>>, ApiError> {
    if !q.prefix.is_empty() {
        check_key(&q.prefix)?;
    }
    let (_, store) = parts(&state)?;
    Ok(Json(store.user_data_keys(user.id, &q.prefix).await?))
}

pub async fn screens(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> Result<Json<Vec<ScreenOut>>, ApiError> {
    let (_, store) = parts(&state)?;
    Ok(Json(store.screens_by_owner(user.id).await?.into_iter().map(ScreenOut::from).collect()))
}

pub async fn screen_delete(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(slug): Path<String>,
) -> Result<StatusCode, ApiError> {
    let (_, store) = parts(&state)?;
    if !store.delete_screen(user.id, &slug).await? {
        return Err(ApiError::NotFound);
    }
    // Alerts on that screen went with it.
    if let Some(alerts) = &state.alerts {
        alerts.reload();
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_keys_are_restricted() {
        assert!(check_key("drawings:binance:BTC-USDT").is_ok());
        assert!(check_key("chart.prefs").is_ok());
        assert!(check_key("").is_err());
        assert!(check_key("../etc").is_err());
        assert!(check_key(&"a".repeat(121)).is_err());
    }
}
