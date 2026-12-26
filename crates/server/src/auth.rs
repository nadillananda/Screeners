//! Passkey accounts and cookie sessions.
//!
//! - Accounts have no password. A user signs up with a display name and a
//!   passkey, and signs in by picking a passkey; no username is typed.
//! - Ceremony state (the challenge between "start" and "finish") lives in
//!   memory for five minutes, keyed by a random id in a short-lived cookie.
//! - Sessions are random 256-bit tokens in an `HttpOnly`, `Secure` cookie.
//!   The database stores only their SHA-256 hash. A session lasts 30 days
//!   from its last use (renewed when the app loads), and a year at most. Browsers accept `Secure`
//!   cookies from `http://localhost` too, so local development still works
//!   (older Safari releases are the exception).

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use screeners_store::{StoredPasskey, User};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;
use webauthn_rs::prelude::{
    DiscoverableAuthentication, Passkey, PasskeyRegistration, Url, Webauthn, WebauthnBuilder,
};

use crate::app::AppState;
use crate::error::ApiError;

pub const SESSION_COOKIE: &str = "screeners_session";
pub const CEREMONY_COOKIE: &str = "screeners_ceremony";
const SESSION_DAYS: i64 = 30;
/// A session renews while used, but never lives longer than this.
pub const SESSION_MAX_DAYS: i32 = 365;
const CEREMONY_TTL: Duration = Duration::from_secs(300);
const MAX_CEREMONIES: usize = 10_000;

pub enum Ceremony {
    Register { user_id: Uuid, display_name: String, state: PasskeyRegistration },
    AddPasskey { user_id: Uuid, state: PasskeyRegistration },
    Login(DiscoverableAuthentication),
}

pub struct Auth {
    pub webauthn: Webauthn,
    ceremonies: Mutex<HashMap<String, (Instant, Ceremony)>>,
}

impl Auth {
    /// `public_url` is where people open the app, e.g. `https://screeners.example`.
    pub fn new(public_url: &Url) -> anyhow::Result<Self> {
        let host =
            public_url.host_str().ok_or_else(|| anyhow::anyhow!("PUBLIC_URL has no host"))?;
        let local = host == "localhost" || host == "127.0.0.1";
        let webauthn = WebauthnBuilder::new(host, public_url)?
            .rp_name("Screeners")
            // Local development runs on several ports (Vite, Docker).
            .allow_any_port(local)
            .build()?;
        Ok(Self { webauthn, ceremonies: Mutex::new(HashMap::new()) })
    }

    /// Stores a ceremony and returns the cookie that refers to it.
    pub fn begin(&self, ceremony: Ceremony) -> Result<Cookie<'static>, ApiError> {
        let mut map = self.ceremonies.lock().unwrap_or_else(PoisonError::into_inner);
        map.retain(|_, (at, _)| at.elapsed() < CEREMONY_TTL);
        if map.len() >= MAX_CEREMONIES {
            return Err(ApiError::RateLimited);
        }
        let id = random_token()?;
        map.insert(id.clone(), (Instant::now(), ceremony));
        Ok(self.cookie(CEREMONY_COOKIE, id, time::Duration::seconds(300), SameSite::Strict))
    }

    /// Takes the ceremony named by the request's cookie. One use only.
    pub fn take(&self, jar: &CookieJar) -> Option<Ceremony> {
        let id = jar.get(CEREMONY_COOKIE)?.value().to_string();
        let mut map = self.ceremonies.lock().unwrap_or_else(PoisonError::into_inner);
        let (at, ceremony) = map.remove(&id)?;
        (at.elapsed() < CEREMONY_TTL).then_some(ceremony)
    }

    pub fn session_cookie(&self, token: String) -> Cookie<'static> {
        self.cookie(SESSION_COOKIE, token, time::Duration::days(SESSION_DAYS), SameSite::Lax)
    }

    pub fn expired(&self, name: &'static str) -> Cookie<'static> {
        self.cookie(name, String::new(), time::Duration::ZERO, SameSite::Lax)
    }

    fn cookie(
        &self,
        name: &'static str,
        value: String,
        max_age: time::Duration,
        same_site: SameSite,
    ) -> Cookie<'static> {
        Cookie::build((name, value))
            .path("/")
            .http_only(true)
            .secure(true)
            .same_site(same_site)
            .max_age(max_age)
            .build()
    }
}

/// 32 bytes from the OS random source, base64url. If that source ever
/// fails, no token is issued at all.
pub fn random_token() -> Result<String, ApiError> {
    let mut buf = [0u8; 32];
    getrandom::fill(&mut buf).map_err(|err| {
        tracing::error!(%err, "random source failed");
        ApiError::Internal
    })?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

pub fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub fn session_expiry() -> OffsetDateTime {
    OffsetDateTime::now_utc() + time::Duration::days(SESSION_DAYS)
}

/// A display name: trimmed, 1 to 64 characters, no control characters.
pub fn clean_name(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(ApiError::BadRequest("name must be 1 to 64 characters".into()));
    }
    Ok(name.to_string())
}

pub fn parse_passkey(stored: &StoredPasskey) -> Option<Passkey> {
    serde_json::from_value(stored.passkey.clone()).ok()
}

/// The signed-in user, if any.
pub struct MaybeUser(pub Option<User>);

impl FromRequestParts<AppState> for MaybeUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Some(store) = &state.store else { return Ok(Self(None)) };
        let jar = CookieJar::from_headers(&parts.headers);
        let Some(token) = jar.get(SESSION_COOKIE).map(|c| c.value().to_string()) else {
            return Ok(Self(None));
        };
        Ok(Self(store.session_user(&token_hash(&token)).await?))
    }
}

/// The signed-in user; 401 otherwise, 503 when accounts are off.
pub struct RequireUser(pub User);

impl FromRequestParts<AppState> for RequireUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Tells the client to hide account features instead of asking it
        // to sign in when there is no database.
        if state.auth.is_none() {
            return Err(ApiError::Unavailable("accounts"));
        }
        match MaybeUser::from_request_parts(parts, state).await?.0 {
            Some(user) => Ok(Self(user)),
            None => Err(ApiError::Unauthorized),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_and_hash_to_32_bytes() {
        let a = random_token().unwrap_or_default();
        let b = random_token().unwrap_or_default();
        assert_ne!(a, b);
        assert_eq!(a.len(), 43, "32 bytes in unpadded base64url");
        assert_eq!(token_hash(&a).len(), 32);
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  Ada  ").ok().as_deref(), Some("Ada"));
        assert!(clean_name("").is_err());
        assert!(clean_name(&"x".repeat(65)).is_err());
        assert!(clean_name("bad\u{7}name").is_err());
    }

    #[test]
    fn ceremonies_are_single_use() {
        let url = Url::parse("http://localhost:8080").unwrap_or_else(|_| panic!());
        let auth = Auth::new(&url).unwrap_or_else(|e| panic!("{e}"));
        let (_, state) =
            auth.webauthn.start_discoverable_authentication().unwrap_or_else(|e| panic!("{e}"));
        let cookie = auth.begin(Ceremony::Login(state)).unwrap_or_else(|_| panic!());
        let jar = CookieJar::new().add(cookie);
        assert!(auth.take(&jar).is_some());
        assert!(auth.take(&jar).is_none());
    }
}
