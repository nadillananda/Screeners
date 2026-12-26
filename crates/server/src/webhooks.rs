//! Signed webhook delivery. Webhook URLs come from users, so they go
//! through the checks in [`crate::outbound`].

use hmac::{Hmac, KeyInit, Mac};
use reqwest::Url;
use sha2::Sha256;

use crate::outbound;

/// Longest webhook URL we store.
const MAX_URL: usize = 500;

/// Checks the shape of a webhook URL when a user saves it.
pub fn validate_url(raw: &str) -> Result<Url, String> {
    outbound::validate_url(raw, MAX_URL)
}

/// Sends `body` with an HMAC-SHA256 signature of `<timestamp>.<body>`.
pub async fn deliver(url: &str, secret: &str, body: &serde_json::Value) -> Result<(), String> {
    let url = validate_url(url)?;
    let client =
        outbound::client_for(&url, concat!("screeners-webhook/", env!("CARGO_PKG_VERSION")))
            .await?;
    let payload = serde_json::to_vec(body).map_err(|e| e.to_string())?;
    let timestamp = time::OffsetDateTime::now_utc().unix_timestamp().to_string();
    let res = client
        .post(url)
        .header("content-type", "application/json")
        .header("x-screeners-timestamp", &timestamp)
        .header("x-screeners-signature", format!("sha256={}", sign(secret, &timestamp, &payload)))
        .body(payload)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if res.status().is_success() {
        Ok(())
    } else {
        Err(format!("the endpoint answered {}", res.status()))
    }
}

/// Hex HMAC-SHA256 of `<timestamp>.<body>`. Receivers recompute it with the
/// alert's secret and reject old timestamps.
pub fn sign(secret: &str, timestamp: &str, body: &[u8]) -> String {
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return String::new();
    };
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body);
    mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_are_stable() {
        // Same inputs, same signature; a different secret changes it.
        let a = sign("secret", "1700000000", b"{}");
        assert_eq!(a, sign("secret", "1700000000", b"{}"));
        assert_ne!(a, sign("other", "1700000000", b"{}"));
        assert_eq!(a.len(), 64);
        // Known value (Python: hmac.new(b"secret", b"1700000000.{}", sha256)), so
        // a crypto crate upgrade cannot change what receivers have to compute.
        assert_eq!(a, "b8569b78799ff9e3cbff0fc2d63a33a2b57f3282abd07c37ae5e8e7d79a5f163");
    }
}
