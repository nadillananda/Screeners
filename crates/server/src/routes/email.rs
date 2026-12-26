//! Email sign-in: a fallback for people away from their passkeys, and the
//! address check that comes first.
//!
//! - An address is only used for signing in after its owner typed the code
//!   (or opened the link) sent to it while signed in.
//! - Asking for a sign-in link always gets the same answer, whether or not
//!   an account uses the address, and the email goes out in the background
//!   so the reply takes the same time either way.
//! - Links carry a 256-bit token and expire after 15 minutes; only its
//!   SHA-256 is stored. The 6-digit code allows five wrong tries per token,
//!   and each address can get three emails per 15 minutes.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum_extra::extract::cookie::CookieJar;
use screeners_store::{EmailPurpose, Store, UsedToken};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::{Auth, RequireUser, random_token, token_hash};
use crate::email::{LINK_MINUTES, Mailer, normalize, signin_body, verify_body};
use crate::error::ApiError;
use crate::routes::auth::start_session;
use crate::routes::me::{MeOut, me_out};

/// Emails per address per window.
const MAX_PER_WINDOW: u32 = 3;
const WINDOW: Duration = Duration::from_secs(15 * 60);
/// Above this many tracked addresses, stale ones are swept.
const SWEEP_AT: usize = 10_000;

/// Counts emails per address in memory, whether or not an account uses it,
/// so the limit itself says nothing about which addresses have accounts.
#[derive(Default)]
pub struct EmailLimiter {
    sent: Mutex<HashMap<String, (Instant, u32)>>,
}

impl EmailLimiter {
    fn allow(&self, email: &str) -> bool {
        let now = Instant::now();
        let mut sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        if sent.len() > SWEEP_AT {
            sent.retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
        }
        let entry = sent.entry(email.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= WINDOW {
            *entry = (now, 0);
        }
        entry.1 += 1;
        entry.1 <= MAX_PER_WINDOW
    }
}

fn parts(state: &AppState) -> Result<(&Arc<Auth>, &Store, &Arc<Mailer>), ApiError> {
    match (&state.auth, &state.store, &state.mailer) {
        (Some(auth), Some(store), Some(mailer)) => Ok((auth, store, mailer)),
        _ => Err(ApiError::Unavailable("email sign-in")),
    }
}

#[derive(Serialize)]
pub struct MethodsOut {
    passkeys: bool,
    email: bool,
}

/// Which ways to sign in this server offers.
pub async fn methods(State(state): State<AppState>) -> Json<MethodsOut> {
    Json(MethodsOut { passkeys: state.auth.is_some(), email: parts(&state).is_ok() })
}

struct Issued {
    token: String,
    code: String,
    token_hash: Vec<u8>,
    code_hash: Vec<u8>,
}

/// A fresh link token and 6-digit code.
fn issue() -> Result<Issued, ApiError> {
    let token = random_token()?;
    let code = six_digits()?;
    let hash = token_hash(&token);
    Ok(Issued { code_hash: code_hash(&hash, &code), token_hash: hash, token, code })
}

fn six_digits() -> Result<String, ApiError> {
    // Draw until the value falls in an even range, so every code is as likely.
    loop {
        let mut buf = [0u8; 4];
        getrandom::fill(&mut buf).map_err(|_| ApiError::Internal)?;
        let n = u32::from_le_bytes(buf);
        if n < 4_294_000_000 {
            return Ok(format!("{:06}", n % 1_000_000));
        }
    }
}

/// The code's hash is salted with its token's hash.
fn code_hash(token_hash: &[u8], code: &str) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(token_hash);
    h.update(code.as_bytes());
    h.finalize().to_vec()
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn expiry() -> OffsetDateTime {
    OffsetDateTime::now_utc() + time::Duration::minutes(LINK_MINUTES)
}

fn invalid() -> ApiError {
    ApiError::BadRequest(
        "that link or code does not work any more, please ask for a new one".into(),
    )
}

/// Checks a typed code against the newest live token. A wrong code counts
/// against that token.
async fn use_code(
    store: &Store,
    email: Option<&str>,
    user_id: Option<Uuid>,
    purpose: EmailPurpose,
    code: &str,
) -> Result<Option<UsedToken>, ApiError> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    let Some((hash, stored)) = store.latest_email_token(email, user_id, purpose).await? else {
        return Ok(None);
    };
    if same(&code_hash(&hash, code), &stored) {
        Ok(store.use_email_token(&hash, purpose).await?)
    } else {
        store.wrong_email_code(&hash).await?;
        Ok(None)
    }
}

#[derive(Deserialize)]
pub struct EmailIn {
    email: String,
}

/// Sends a sign-in link if an account uses the address. Same answer either way.
pub async fn start(
    State(state): State<AppState>,
    Json(body): Json<EmailIn>,
) -> Result<StatusCode, ApiError> {
    let (_, store, mailer) = parts(&state)?;
    let email = normalize(&body.email)
        .ok_or_else(|| ApiError::BadRequest("that does not look like an email address".into()))?;
    if !state.email_limiter.allow(&email) {
        return Err(ApiError::RateLimited);
    }
    if let Some(user) = store.user_by_email(&email).await? {
        let t = issue()?;
        store
            .create_email_token(
                &t.token_hash,
                &t.code_hash,
                user.id,
                EmailPurpose::SignIn,
                &email,
                expiry(),
            )
            .await?;
        let link = state.cfg.link(&format!("/?signin={}", t.token));
        let mailer = Arc::clone(mailer);
        tokio::spawn(async move {
            let body = signin_body(&link, &t.code);
            if let Err(err) = mailer.send(&email, "Your Screeners sign-in link", body).await {
                tracing::warn!(%err, "sign-in email failed");
            }
        });
    }
    Ok(StatusCode::ACCEPTED)
}

/// A token from a link, or an address with the code from the email.
#[derive(Deserialize)]
pub struct FinishIn {
    token: Option<String>,
    email: Option<String>,
    code: Option<String>,
}

pub async fn finish(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(body): Json<FinishIn>,
) -> Result<(CookieJar, Json<MeOut>), ApiError> {
    let (auth, store, _) = parts(&state)?;
    let used = match (body.token, body.email, body.code) {
        (Some(token), _, _) => {
            store.use_email_token(&token_hash(&token), EmailPurpose::SignIn).await?
        }
        (None, Some(email), Some(code)) => {
            let email = normalize(&email).ok_or_else(invalid)?;
            use_code(store, Some(&email), None, EmailPurpose::SignIn, &code).await?
        }
        _ => {
            return Err(ApiError::BadRequest(
                "send the link token, or the address and code".into(),
            ));
        }
    }
    .ok_or_else(invalid)?;
    let user = store.user(used.user_id).await?.ok_or_else(invalid)?;
    // The address may have been removed from the account since.
    if store.user_email(user.id).await?.as_deref() != Some(used.email.as_str()) {
        return Err(invalid());
    }
    let jar = start_session(auth, store, &user, &headers, jar).await?;
    Ok((jar, Json(me_out(store, user).await?)))
}

/// Sends a code to an address the signed-in user wants to sign in with.
pub async fn add(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<EmailIn>,
) -> Result<StatusCode, ApiError> {
    let (_, store, mailer) = parts(&state)?;
    let email = normalize(&body.email)
        .ok_or_else(|| ApiError::BadRequest("that does not look like an email address".into()))?;
    if !state.email_limiter.allow(&email) {
        return Err(ApiError::RateLimited);
    }
    let t = issue()?;
    store
        .create_email_token(
            &t.token_hash,
            &t.code_hash,
            user.id,
            EmailPurpose::Verify,
            &email,
            expiry(),
        )
        .await?;
    let link = state.cfg.link(&format!("/?verify={}", t.token));
    let mailer = Arc::clone(mailer);
    tokio::spawn(async move {
        let body = verify_body(&link, &t.code);
        if let Err(err) = mailer.send(&email, "Confirm your email for Screeners", body).await {
            tracing::warn!(%err, "address check email failed");
        }
    });
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize)]
pub struct VerifyIn {
    token: Option<String>,
    code: Option<String>,
}

/// Saves the address once its code or link comes back.
pub async fn verify(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<VerifyIn>,
) -> Result<Json<MeOut>, ApiError> {
    let (_, store, _) = parts(&state)?;
    let used = match (body.token, body.code) {
        (Some(token), _) => {
            store.use_email_token(&token_hash(&token), EmailPurpose::Verify).await?
        }
        (None, Some(code)) => {
            use_code(store, None, Some(user.id), EmailPurpose::Verify, &code).await?
        }
        _ => return Err(ApiError::BadRequest("send the link token or the code".into())),
    }
    .ok_or_else(invalid)?;
    if used.user_id != user.id {
        return Err(ApiError::BadRequest(
            "that link belongs to another account; open it where that account is signed in".into(),
        ));
    }
    if !store.set_user_email(user.id, &used.email).await? {
        return Err(ApiError::Conflict(
            "another account already signs in with that address".into(),
        ));
    }
    Ok(Json(me_out(store, user).await?))
}

pub async fn remove(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> Result<Json<MeOut>, ApiError> {
    let store = state.store.as_ref().ok_or(ApiError::Unavailable("accounts"))?;
    store.clear_user_email(user.id).await?;
    Ok(Json(me_out(store, user).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_six_digits_and_hashed_with_their_token() {
        for _ in 0..50 {
            let c = six_digits().unwrap_or_default();
            assert_eq!(c.len(), 6);
            assert!(c.bytes().all(|b| b.is_ascii_digit()));
        }
        let t = issue().unwrap_or_else(|_| panic!("issue"));
        assert_eq!(t.token_hash, token_hash(&t.token));
        assert!(same(&code_hash(&t.token_hash, &t.code), &t.code_hash));
        assert!(!same(&code_hash(&t.token_hash, "000000x"), &t.code_hash));
        assert!(!same(&code_hash(b"other", &t.code), &t.code_hash));
    }

    #[test]
    fn three_emails_per_address_per_window() {
        let limiter = EmailLimiter::default();
        assert!((0..3).all(|_| limiter.allow("a@example.com")));
        assert!(!limiter.allow("a@example.com"));
        assert!(limiter.allow("b@example.com"), "per address");
    }
}
