//! Web Push: alert notifications on the user's devices, even with no tab
//! open.
//!
//! - Each message is encrypted for one browser with `aes128gcm` (RFC 8291):
//!   a fresh P-256 key per message, combined with the browser's public key
//!   and auth secret. Push services only see ciphertext.
//! - Each request carries a VAPID token (RFC 8292): an ES256 JWT for the
//!   push service's origin, signed with the server's key. The key is made
//!   once and kept in the database, unless `VAPID_PRIVATE_KEY` gives one.
//! - Push service URLs come from browsers, so requests go through the same
//!   checks as webhooks ([`crate::outbound`]).

use std::sync::Arc;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hkdf::Hkdf;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::{PublicKey, SecretKey};
use reqwest::Url;
use screeners_core::{AlertEvent, AlertKind};
use screeners_feeds::ErrorChain;
use screeners_store::{PushSubscription, Store};
use serde::Serialize;
use sha2::Sha256;
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::outbound;

/// Name of the VAPID key in `server_keys`.
pub const KEY_NAME: &str = "vapid";
/// How long a push service keeps a message for an offline device.
const TTL_SECONDS: u32 = 3600;
/// Push services accept 4,096 bytes of body; the encryption adds 103.
const MAX_PLAINTEXT: usize = 3000;
/// VAPID tokens may live up to 24 hours.
const TOKEN_SECONDS: i64 = 12 * 3600;
/// Deliveries in flight at once.
const SLOTS: usize = 32;
/// Events listed in one notification before "and N more".
const LISTED: usize = 4;
const USER_AGENT: &str = concat!("screeners-push/", env!("CARGO_PKG_VERSION"));

/// The server's VAPID identity.
pub struct Vapid {
    key: SigningKey,
    /// Uncompressed public key, 65 bytes.
    public: Vec<u8>,
    /// Contact for push services: a `mailto:` or `https:` URL.
    subject: String,
}

impl Vapid {
    pub fn new(secret: &[u8], subject: String) -> Result<Self, String> {
        let secret = SecretKey::from_slice(secret).map_err(|_| "not a P-256 private key")?;
        let public = secret.public_key().to_sec1_bytes().to_vec();
        Ok(Self { key: SigningKey::from(&secret), public, subject })
    }

    /// The application server key browsers subscribe with, base64url.
    pub fn public_key(&self) -> String {
        URL_SAFE_NO_PAD.encode(&self.public)
    }

    /// `Authorization` header for a request to `endpoint` at `now` (Unix s).
    pub fn authorization(&self, endpoint: &Url, now: i64) -> String {
        let header = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims = serde_json::json!({
            "aud": endpoint.origin().ascii_serialization(),
            "exp": now + TOKEN_SECONDS,
            "sub": self.subject,
        });
        let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
        let input = format!("{header}.{claims}");
        let signature: Signature = self.key.sign(input.as_bytes());
        format!(
            "vapid t={input}.{}, k={}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes()),
            self.public_key()
        )
    }
}

/// 32 random bytes that form a valid P-256 private key.
pub fn random_secret() -> Result<Vec<u8>, String> {
    for _ in 0..8 {
        let mut buf = [0u8; 32];
        getrandom::fill(&mut buf).map_err(|e| format!("random source failed: {e}"))?;
        if SecretKey::from_slice(&buf).is_ok() {
            return Ok(buf.to_vec());
        }
    }
    Err("could not make a key".into())
}

/// Checks a browser's subscription keys: a P-256 public key in
/// uncompressed form and a 16-byte auth secret.
pub fn valid_keys(p256dh: &[u8], auth: &[u8]) -> bool {
    p256dh.len() == 65 && auth.len() == 16 && PublicKey::from_sec1_bytes(p256dh).is_ok()
}

/// The `aes128gcm` body for one browser (RFC 8291, section 3.4).
pub fn encrypt(ua_public: &[u8], auth: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let secret = SecretKey::from_slice(&random_secret()?).map_err(|_| "bad key")?;
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| format!("random source failed: {e}"))?;
    encrypt_with(ua_public, auth, plaintext, &secret, salt)
}

fn encrypt_with(
    ua_public: &[u8],
    auth: &[u8],
    plaintext: &[u8],
    as_secret: &SecretKey,
    salt: [u8; 16],
) -> Result<Vec<u8>, String> {
    if plaintext.len() > MAX_PLAINTEXT {
        return Err("message too long".into());
    }
    let ua = PublicKey::from_sec1_bytes(ua_public).map_err(|_| "bad browser key")?;
    let as_public = as_secret.public_key().to_sec1_bytes();
    let shared =
        p256::elliptic_curve::ecdh::diffie_hellman(as_secret.to_nonzero_scalar(), ua.as_affine());

    // Mix the shared secret with the browser's auth secret.
    let mut key_info = b"WebPush: info\0".to_vec();
    key_info.extend_from_slice(ua_public);
    key_info.extend_from_slice(&as_public);
    let mut ikm = [0u8; 32];
    Hkdf::<Sha256>::new(Some(auth), shared.raw_secret_bytes())
        .expand(&key_info, &mut ikm)
        .map_err(|_| "hkdf")?;

    // Content key and nonce (RFC 8188).
    let hk = Hkdf::<Sha256>::new(Some(&salt), &ikm);
    let mut cek = [0u8; 16];
    let mut nonce = [0u8; 12];
    hk.expand(b"Content-Encoding: aes128gcm\0", &mut cek).map_err(|_| "hkdf")?;
    hk.expand(b"Content-Encoding: nonce\0", &mut nonce).map_err(|_| "hkdf")?;

    // One record: the message, then the "last record" delimiter.
    let mut record = plaintext.to_vec();
    record.push(2);
    let cipher = Aes128Gcm::new_from_slice(&cek).map_err(|_| "aes key")?;
    let sealed =
        cipher.encrypt(&Nonce::from(nonce), record.as_slice()).map_err(|_| "encrypt failed")?;

    // Header: salt, record size, key id length, key id (our public key).
    let mut body = Vec::with_capacity(86 + sealed.len());
    body.extend_from_slice(&salt);
    body.extend_from_slice(&4096u32.to_be_bytes());
    body.push(u8::try_from(as_public.len()).map_err(|_| "key too long")?);
    body.extend_from_slice(&as_public);
    body.extend_from_slice(&sealed);
    Ok(body)
}

/// What the service worker shows.
#[derive(Debug, Clone, Serialize)]
pub struct Notification {
    pub title: String,
    pub body: String,
    /// Notifications with the same tag replace each other.
    pub tag: String,
    /// Opened when the notification is clicked. A path on this site.
    pub url: String,
    /// Unix milliseconds.
    pub at: i64,
}

/// One notification for the events one alert produced in one check.
pub fn alert_notification(
    screen_name: &str,
    screen_slug: &str,
    events: &[AlertEvent],
) -> Option<Notification> {
    let first = events.first()?;
    let mut lines: Vec<String> = events
        .iter()
        .take(LISTED)
        .map(|e| {
            let verb = if e.kind == AlertKind::Enter { "entered" } else { "left" };
            format!("{} {verb} at {}", pair_label(&e.pair_id), format_price(e.price))
        })
        .collect();
    if events.len() > LISTED {
        lines.push(format!("and {} more", events.len() - LISTED));
    }
    let url = if events.len() == 1 {
        format!("/?chart={}", first.pair_id)
    } else {
        format!("/?s={screen_slug}")
    };
    Some(Notification {
        title: format!("“{screen_name}”"),
        body: lines.join("\n"),
        tag: format!("alert:{}:{}", first.alert_id, first.at),
        url,
        at: first.at,
    })
}

/// `binance:BTC-USDT` to `BTC/USDT`.
fn pair_label(pair_id: &str) -> String {
    let rest = pair_id.split_once(':').map_or(pair_id, |(_, r)| r);
    rest.replacen('-', "/", 1)
}

/// Like the web app: grouped with two decimals from 1 up, four significant
/// digits below.
pub fn format_price(v: f64) -> String {
    if !v.is_finite() {
        return "–".into();
    }
    if v.abs() < 1.0 {
        if v == 0.0 {
            return "0.0000".into();
        }
        let decimals = (3 - v.abs().log10().floor() as i64).clamp(0, 12) as usize;
        return format!("{v:.decimals$}");
    }
    let fixed = format!("{:.2}", v.abs());
    let (int, frac) = fixed.split_once('.').unwrap_or((&fixed, "00"));
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{}{grouped}.{frac}", if v < 0.0 { "-" } else { "" })
}

pub enum Outcome {
    Sent,
    /// The push service no longer knows this subscription.
    Gone,
    Failed(String),
}

pub struct Push {
    pub vapid: Vapid,
    slots: Semaphore,
}

impl Push {
    /// Loads the VAPID key: `VAPID_PRIVATE_KEY` when set, otherwise the one
    /// in the database, made on first start.
    pub async fn load(
        store: &Store,
        configured: Option<&str>,
        subject: String,
    ) -> anyhow::Result<Self> {
        let secret = match configured {
            Some(b64) => URL_SAFE_NO_PAD
                .decode(b64.trim().trim_end_matches('='))
                .map_err(|_| anyhow::anyhow!("VAPID_PRIVATE_KEY is not base64url"))?,
            None => {
                let fresh = random_secret().map_err(anyhow::Error::msg)?;
                store.server_key(KEY_NAME, &fresh).await?
            }
        };
        let vapid = Vapid::new(&secret, subject).map_err(anyhow::Error::msg)?;
        Ok(Self { vapid, slots: Semaphore::new(SLOTS) })
    }

    /// Delivers one notification to one browser.
    pub async fn send(&self, sub: &PushSubscription, note: &Notification) -> Outcome {
        let Ok(_slot) = self.slots.acquire().await else {
            return Outcome::Failed("shutting down".into());
        };
        match self.try_send(sub, note).await {
            Ok(outcome) => outcome,
            Err(err) => Outcome::Failed(err),
        }
    }

    async fn try_send(
        &self,
        sub: &PushSubscription,
        note: &Notification,
    ) -> Result<Outcome, String> {
        let url = outbound::validate_url(&sub.endpoint, 2048)?;
        let client = outbound::client_for(&url, USER_AGENT).await?;
        let payload = serde_json::to_vec(note).map_err(|e| e.to_string())?;
        let body = encrypt(&sub.p256dh, &sub.auth, &payload)?;
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let res = client
            .post(url.clone())
            .header("ttl", TTL_SECONDS.to_string())
            .header("urgency", "high")
            .header("content-encoding", "aes128gcm")
            .header("content-type", "application/octet-stream")
            .header("authorization", self.vapid.authorization(&url, now))
            .body(body)
            .send()
            .await
            .map_err(|e| ErrorChain(&e).to_string())?;
        let status = res.status();
        Ok(match status.as_u16() {
            200..=299 => Outcome::Sent,
            404 | 410 => Outcome::Gone,
            _ => Outcome::Failed(format!("the push service answered {status}")),
        })
    }

    /// Sends to every device of a user and records each result. Returns how
    /// many deliveries succeeded and failed.
    pub async fn send_to_user(
        self: &Arc<Self>,
        store: &Store,
        user_id: Uuid,
        note: &Notification,
    ) -> (usize, usize) {
        let subs = match store.push_subscriptions(user_id).await {
            Ok(subs) => subs,
            Err(err) => {
                tracing::warn!(err = %ErrorChain(&err), "loading push subscriptions failed");
                return (0, 0);
            }
        };
        let sends = subs.iter().map(|sub| async move { (sub.id, self.send(sub, note).await) });
        let mut sent = 0;
        let mut failed = 0;
        for (id, outcome) in futures_util::future::join_all(sends).await {
            let (ok, gone) = match outcome {
                Outcome::Sent => (true, false),
                Outcome::Gone => (false, true),
                Outcome::Failed(err) => {
                    tracing::info!(subscription = %id, %err, "push failed");
                    (false, false)
                }
            };
            if ok {
                sent += 1;
            } else {
                failed += 1;
            }
            if let Err(err) = store.record_push(id, ok, gone).await {
                tracing::warn!(err = %ErrorChain(&err), "recording push failed");
            }
        }
        (sent, failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes_gcm::aead::Aead;
    use p256::ecdsa::VerifyingKey;
    use p256::ecdsa::signature::Verifier;

    fn b64(s: &str) -> Vec<u8> {
        URL_SAFE_NO_PAD.decode(s.replace([' ', '\n'], "")).unwrap_or_else(|e| panic!("{s}: {e}"))
    }

    /// The example in RFC 8291, section 5 and appendix A.
    #[test]
    fn matches_the_rfc_8291_example() {
        let as_secret = SecretKey::from_slice(&b64("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw"))
            .unwrap_or_else(|_| panic!("key"));
        let ua_public = b64(
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        );
        let auth = b64("BTBZMqHH6r4Tts7J_aSIgg");
        let salt: [u8; 16] =
            b64("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap_or_else(|_| panic!("salt"));
        let body = encrypt_with(
            &ua_public,
            &auth,
            b"When I grow up, I want to be a watermelon",
            &as_secret,
            salt,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let expected = b64("DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27ml
             mlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPT
             pK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN");
        assert_eq!(body, expected);
    }

    /// Decrypts like a browser would, to check fresh keys and salts.
    fn decrypt(ua_secret: &SecretKey, auth: &[u8], body: &[u8]) -> Vec<u8> {
        let salt = &body[..16];
        let id_len = usize::from(body[20]);
        let as_public = &body[21..21 + id_len];
        let sealed = &body[21 + id_len..];
        let ua_public = ua_secret.public_key().to_sec1_bytes();
        let as_key = PublicKey::from_sec1_bytes(as_public).unwrap_or_else(|_| panic!("as key"));
        let shared = p256::elliptic_curve::ecdh::diffie_hellman(
            ua_secret.to_nonzero_scalar(),
            as_key.as_affine(),
        );
        let mut info = b"WebPush: info\0".to_vec();
        info.extend_from_slice(&ua_public);
        info.extend_from_slice(as_public);
        let mut ikm = [0u8; 32];
        Hkdf::<Sha256>::new(Some(auth), shared.raw_secret_bytes())
            .expand(&info, &mut ikm)
            .unwrap_or_else(|_| panic!("hkdf"));
        let hk = Hkdf::<Sha256>::new(Some(salt), &ikm);
        let (mut cek, mut nonce) = ([0u8; 16], [0u8; 12]);
        hk.expand(b"Content-Encoding: aes128gcm\0", &mut cek).unwrap_or_else(|_| panic!());
        hk.expand(b"Content-Encoding: nonce\0", &mut nonce).unwrap_or_else(|_| panic!());
        let cipher = Aes128Gcm::new_from_slice(&cek).unwrap_or_else(|_| panic!());
        let mut plain =
            cipher.decrypt(&Nonce::from(nonce), sealed).unwrap_or_else(|_| panic!("decrypt"));
        assert_eq!(plain.pop(), Some(2), "last-record delimiter");
        plain
    }

    #[test]
    fn fresh_messages_decrypt_and_differ() {
        let ua_secret = SecretKey::from_slice(&random_secret().unwrap_or_default())
            .unwrap_or_else(|_| panic!("key"));
        let ua_public = ua_secret.public_key().to_sec1_bytes();
        let auth = [7u8; 16];
        assert!(valid_keys(&ua_public, &auth));
        let a = encrypt(&ua_public, &auth, b"hello").unwrap_or_else(|e| panic!("{e}"));
        let b = encrypt(&ua_public, &auth, b"hello").unwrap_or_else(|e| panic!("{e}"));
        assert_ne!(a, b, "new key and salt every time");
        assert_eq!(decrypt(&ua_secret, &auth, &a), b"hello");
        assert!(encrypt(&ua_public, &auth, &[b'x'; MAX_PLAINTEXT + 1]).is_err());
        assert!(!valid_keys(&ua_public[..64], &auth));
        assert!(!valid_keys(&[4u8; 65], &auth), "not a point on the curve");
    }

    #[test]
    fn vapid_tokens_verify_with_the_public_key() {
        let vapid =
            Vapid::new(&random_secret().unwrap_or_default(), "mailto:ops@example.com".into())
                .unwrap_or_else(|e| panic!("{e}"));
        let endpoint =
            Url::parse("https://fcm.googleapis.com/fcm/send/abc").unwrap_or_else(|_| panic!());
        let header = vapid.authorization(&endpoint, 1_800_000_000);
        let rest = header.strip_prefix("vapid t=").unwrap_or_else(|| panic!("{header}"));
        let (token, key) = rest.split_once(", k=").unwrap_or_else(|| panic!("{header}"));
        assert_eq!(key, vapid.public_key());
        let (signed, sig) = token.rsplit_once('.').unwrap_or_else(|| panic!());
        let claims = signed.split('.').nth(1).unwrap_or_default();
        let claims: serde_json::Value =
            serde_json::from_slice(&b64(claims)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(claims["aud"], "https://fcm.googleapis.com");
        assert_eq!(claims["sub"], "mailto:ops@example.com");
        assert_eq!(claims["exp"], 1_800_000_000 + TOKEN_SECONDS);
        let verifier =
            VerifyingKey::from_sec1_bytes(&b64(key)).unwrap_or_else(|_| panic!("public key"));
        let sig = Signature::from_slice(&b64(sig)).unwrap_or_else(|_| panic!("signature"));
        assert!(verifier.verify(signed.as_bytes(), &sig).is_ok());
    }

    #[test]
    fn notifications_list_a_few_events() {
        let event = |pair: &str, kind, price| AlertEvent {
            alert_id: "a1".into(),
            screen_name: "Breakouts".into(),
            pair_id: pair.into(),
            kind,
            price,
            at: 5,
        };
        let one = alert_notification(
            "Breakouts",
            "abcdefgh",
            &[event("binance:BTC-USDT", AlertKind::Enter, 97012.345)],
        )
        .unwrap_or_else(|| panic!());
        assert_eq!(one.title, "“Breakouts”");
        assert_eq!(one.body, "BTC/USDT entered at 97,012.35");
        assert_eq!(one.url, "/?chart=binance:BTC-USDT");
        assert_eq!(one.tag, "alert:a1:5");
        let many: Vec<AlertEvent> =
            (0..6).map(|i| event(&format!("okx:C{i}-USDT"), AlertKind::Leave, 0.012345)).collect();
        let note = alert_notification("Breakouts", "abcdefgh", &many).unwrap_or_else(|| panic!());
        assert_eq!(note.body.lines().count(), 5);
        assert!(note.body.starts_with("C0/USDT left at 0.01235"));
        assert!(note.body.ends_with("and 2 more"));
        assert_eq!(note.url, "/?s=abcdefgh");
        assert!(alert_notification("x", "y", &[]).is_none());
    }

    #[test]
    fn prices_read_like_the_web_app() {
        assert_eq!(format_price(1234567.891), "1,234,567.89");
        assert_eq!(format_price(42.0), "42.00");
        assert_eq!(format_price(0.5), "0.5000");
        assert_eq!(format_price(0.000123456), "0.0001235");
        assert_eq!(format_price(-1500.0), "-1,500.00");
    }
}
