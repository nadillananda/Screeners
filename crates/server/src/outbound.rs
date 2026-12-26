//! Requests to addresses that users hand us: webhook URLs and the push
//! service URLs that browsers give out.
//!
//! Such an address must not get the server to call something on its own
//! network:
//! - only `https`, on any port;
//! - every address the host resolves to must be public;
//! - the connection is pinned to the checked address, so a DNS answer that
//!   changes between the check and the request cannot slip through;
//! - no redirects and short timeouts.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use reqwest::Url;

const TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Checks the shape of a user-supplied URL before it is saved.
pub fn validate_url(raw: &str, max_len: usize) -> Result<Url, String> {
    if raw.len() > max_len {
        return Err("the URL is too long".into());
    }
    let url = Url::parse(raw).map_err(|_| "that is not a valid URL".to_string())?;
    if url.scheme() != "https" {
        return Err("the URL must use https".into());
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

/// An HTTP client that can only reach `url`'s host, at an address checked
/// to be public right now.
pub async fn client_for(url: &Url, user_agent: &'static str) -> Result<reqwest::Client, String> {
    let host = url.host_str().ok_or("no host")?.to_string();
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|e| format!("could not resolve {host}: {e}"))?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| !is_public(a.ip())) {
        return Err(format!("{host} resolves to a private address"));
    }
    reqwest::Client::builder()
        .resolve(&host, addrs[0])
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .connect_timeout(CONNECT_TIMEOUT)
        .user_agent(user_agent)
        .build()
        .map_err(|e| e.to_string())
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
        assert!(validate_url("https://hooks.example.com/x?y=1", 500).is_ok());
        assert!(validate_url("http://hooks.example.com/x", 500).is_err());
        assert!(validate_url("https://127.0.0.1/x", 500).is_err());
        assert!(validate_url("https://[::1]/x", 500).is_err());
        assert!(validate_url("https://user:pass@example.com/", 500).is_err());
        assert!(validate_url("not a url", 500).is_err());
    }
}
