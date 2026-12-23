//! Sign up, sign in and sign out with passkeys.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, header};
use axum_extra::extract::cookie::CookieJar;
use screeners_store::{Store, User};
use serde::Deserialize;
use uuid::Uuid;
use webauthn_rs::prelude::{
    CreationChallengeResponse, Credential, Passkey, PublicKeyCredential,
    RegisterPublicKeyCredential, RequestChallengeResponse, WebauthnError,
};
use webauthn_rs_proto::ResidentKeyRequirement;

use crate::app::AppState;
use crate::auth::{
    Auth, CEREMONY_COOKIE, Ceremony, MaybeUser, SESSION_COOKIE, clean_name, parse_passkey,
    random_token, session_expiry, token_hash,
};
use crate::error::ApiError;
use crate::routes::me::{MeOut, me_out};

pub(crate) fn parts(state: &AppState) -> Result<(&Arc<Auth>, &Store), ApiError> {
    match (&state.auth, &state.store) {
        (Some(auth), Some(store)) => Ok((auth, store)),
        _ => Err(ApiError::Unavailable("accounts")),
    }
}

pub(crate) fn webauthn_failed(err: WebauthnError) -> ApiError {
    tracing::info!(%err, "passkey check failed");
    ApiError::BadRequest("the passkey check did not pass, please try again".into())
}

/// Passkeys must be discoverable so people can sign in without typing a
/// name. webauthn-rs asks for "discouraged" by default.
pub(crate) fn require_discoverable(ccr: &mut CreationChallengeResponse) {
    if let Some(sel) = ccr.public_key.authenticator_selection.as_mut() {
        sel.require_resident_key = true;
        sel.resident_key = Some(ResidentKeyRequirement::Required);
    }
}

pub(crate) async fn start_session(
    auth: &Auth,
    store: &Store,
    user: &User,
    headers: &HeaderMap,
    jar: CookieJar,
) -> Result<CookieJar, ApiError> {
    let token = random_token()?;
    let agent = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    store.create_session(&token_hash(&token), user.id, session_expiry(), agent).await?;
    Ok(jar.add(auth.expired(CEREMONY_COOKIE)).add(auth.session_cookie(token)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterStart {
    display_name: String,
}

pub async fn register_start(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(body): Json<RegisterStart>,
) -> Result<(CookieJar, Json<CreationChallengeResponse>), ApiError> {
    let (auth, _) = parts(&state)?;
    let name = clean_name(&body.display_name)?;
    let user_id = Uuid::new_v4();
    let (mut ccr, reg) = auth
        .webauthn
        .start_passkey_registration(user_id, &name, &name, None)
        .map_err(webauthn_failed)?;
    require_discoverable(&mut ccr);
    let cookie = auth.begin(Ceremony::Register { user_id, display_name: name, state: reg })?;
    Ok((jar.add(cookie), Json(ccr)))
}

#[derive(Deserialize)]
pub struct RegisterFinish {
    credential: RegisterPublicKeyCredential,
    #[serde(default)]
    passkey_name: Option<String>,
}

pub async fn register_finish(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(body): Json<RegisterFinish>,
) -> Result<(CookieJar, Json<MeOut>), ApiError> {
    let (auth, store) = parts(&state)?;
    let Some(Ceremony::Register { user_id, display_name, state: reg }) = auth.take(&jar) else {
        return Err(ApiError::BadRequest("sign-up took too long, please start again".into()));
    };
    let passkey: Passkey = auth
        .webauthn
        .finish_passkey_registration(&body.credential, &reg)
        .map_err(webauthn_failed)?;
    let json = serde_json::to_value(&passkey).map_err(|_| ApiError::Internal)?;
    let label = clean_name(body.passkey_name.as_deref().unwrap_or("Passkey"))?;
    let cred_id: &[u8] = passkey.cred_id().as_ref();
    let user = store
        .create_user_with_passkey(user_id, &display_name, (Uuid::new_v4(), cred_id, &json, &label))
        .await?;
    let jar = start_session(auth, store, &user, &headers, jar).await?;
    Ok((jar, Json(me_out(store, user).await?)))
}

pub async fn login_start(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(CookieJar, Json<RequestChallengeResponse>), ApiError> {
    let (auth, _) = parts(&state)?;
    let (rcr, st) = auth.webauthn.start_discoverable_authentication().map_err(webauthn_failed)?;
    let cookie = auth.begin(Ceremony::Login(st))?;
    Ok((jar.add(cookie), Json(rcr)))
}

#[derive(Deserialize)]
pub struct LoginFinish {
    credential: PublicKeyCredential,
}

pub async fn login_finish(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(body): Json<LoginFinish>,
) -> Result<(CookieJar, Json<MeOut>), ApiError> {
    let (auth, store) = parts(&state)?;
    let Some(Ceremony::Login(st)) = auth.take(&jar) else {
        return Err(ApiError::BadRequest("sign-in took too long, please try again".into()));
    };
    // The browser says which passkey it used; find that one for this user.
    let (user_id, cred_id) = auth
        .webauthn
        .identify_discoverable_authentication(&body.credential)
        .map_err(webauthn_failed)?;
    let user = store.user(user_id).await?.ok_or(ApiError::Unauthorized)?;
    let (stored_id, mut passkey) = store
        .passkeys(user_id)
        .await?
        .into_iter()
        .filter_map(|stored| parse_passkey(&stored).map(|p| (stored.id, p)))
        .find(|(_, p)| AsRef::<[u8]>::as_ref(p.cred_id()) == cred_id)
        .ok_or(ApiError::Unauthorized)?;
    let credential: Credential = passkey.clone().into();
    let result = auth
        .webauthn
        .finish_discoverable_authentication_v2(&body.credential, st, &credential)
        .map_err(|_| ApiError::Unauthorized)?;
    // Moves the signature counter forward. A counter that went backwards
    // would point to a cloned authenticator, and the check above rejects it.
    passkey.update_credential(&result);
    let json = serde_json::to_value(&passkey).map_err(|_| ApiError::Internal)?;
    store.touch_passkey(stored_id, &json).await?;
    let jar = start_session(auth, store, &user, &headers, jar).await?;
    Ok((jar, Json(me_out(store, user).await?)))
}

pub async fn logout(
    State(state): State<AppState>,
    _user: MaybeUser,
    jar: CookieJar,
) -> Result<CookieJar, ApiError> {
    let (auth, store) = parts(&state)?;
    if let Some(token) = jar.get(SESSION_COOKIE) {
        store.delete_session(&token_hash(token.value())).await?;
    }
    Ok(jar.add(auth.expired(SESSION_COOKIE)))
}
