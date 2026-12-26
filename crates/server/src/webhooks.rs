//! Signed webhook delivery with SSRF protection.
//!
//! A webhook URL comes from a user, so the server must not be talked into
//! calling something on its own network:
//! - only `https`, on any port;
//! - every address the host resolves to must be public;
//! - the connection is pinned to the checked address, so a DNS answer that
//!   changes between the check and the request cannot slip through;
//! - no redirects, short timeouts, small bodies.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use reqwest::Url;
use sha2::Sha256;

const TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Checks the shape of a webhook URL when a user saves it.
pub fn validate_url(raw: &str) -> Result<Url, String> {
    if raw.len() > 500 {
        return Err("the URL is too long".into());
    }
    let url = Url::parse(raw).map_err(|_| "that is not a valid URL".to_string())?;
    if url.scheme() != "https" {
        return Err("webhooks must use https".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("put credentials in the path or a query, not before the host".into());
    }
    match url.host() {
        None => Err("the URL needs a host".into()),
        Some(url::Host::Ipv4(ip)) if !is_public(IpAddr::V4(ip)) => {
            Err("private addresses are not allowed".into())
        }
        Some(url::Host::Ipv6(ip)) if !is_public(IpAddr::V6(ip)) => {
            Err("private addresses are not allowed".into())
        }
        Some(_) => Ok(url),
    }
}

/// Sends `body` with an HMAC-SHA256 signature of `<timestamp>.<body>`.
pub async fn deliver(url: &str, secret: &str, body: &serde_json::Value) -> Result<(), String> {
    let url = validate_url(url)?;
    let host = url.host_str().ok_or("no host")?.to_string();
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|e| format!("could not resolve {host}: {e}"))?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| !is_public(a.ip())) {
        return Err(format!("{host} resolves to a private address"));
    }
    let client = reqwest::Client::builder()
        .resolve(&host, addrs[0])
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .connect_timeout(CONNECT_TIMEOUT)
        .user_agent(concat!("screeners-webhook/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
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

/// Publicly routable unicast addresses only.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let s = v6.segments();
            !(v6.is_unspecified()
                || v6.is_loopback()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local fc00::/7
                || (s[0] & 0xffc0) == 0xfe80 // link local fe80::/10
                || (s[0] == 0x2001 && s[1] == 0x0db8) // documentation
                || (s[0] == 0x0064 && s[1] == 0xff9b) // NAT64, may wrap a private v4
                || v6 == Ipv6Addr::UNSPECIFIED)
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (64..128).contains(&b)) // carrier-grade NAT
        || (a == 192 && b == 0 && c == 0) // IETF protocol assignments
        || (a == 198 && (b == 18 || b == 19)) // benchmarking
        || a >= 240) // reserved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_internal_addresses() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "198.18.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
        ] {
            assert!(
                !is_public(ip.parse().unwrap_or_else(|_| panic!("{ip}"))),
                "{ip} should be blocked"
            );
        }
        for ip in ["1.1.1.1", "8.8.8.8", "2606:4700:4700::1111"] {
            assert!(is_public(ip.parse().unwrap_or_else(|_| panic!("{ip}"))), "{ip} should pass");
        }
    }

    #[test]
    fn validates_urls() {
        assert!(validate_url("https://hooks.example.com/x?y=1").is_ok());
        assert!(validate_url("http://hooks.example.com/x").is_err());
        assert!(validate_url("https://127.0.0.1/x").is_err());
        assert!(validate_url("https://[::1]/x").is_err());
        assert!(validate_url("https://user:pass@example.com/").is_err());
        assert!(validate_url("not a url").is_err());
    }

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
