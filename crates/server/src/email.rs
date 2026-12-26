//! Outgoing email for sign-in links and address checks.
//!
//! Only plain-text messages with a link and a code. Links always point at
//! `PUBLIC_URL`, never at the Host header of the request, so a forged Host
//! cannot send people a link to someone else's site.

use std::time::Duration;

use lettre::message::{Mailbox, header::ContentType};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// How long sign-in links and codes work.
pub const LINK_MINUTES: i64 = 15;
const SEND_TIMEOUT: Duration = Duration::from_secs(15);

pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Mailer {
    /// `url` as in lettre: `smtp://host:25` (no TLS, for local catchers),
    /// `smtp://user:pass@host:587?tls=required` (STARTTLS) or
    /// `smtps://user:pass@host:465` (TLS from the start).
    pub fn new(url: &str, from: &str) -> anyhow::Result<Self> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
            .map_err(|e| anyhow::anyhow!("SMTP_URL: {e}"))?
            .timeout(Some(SEND_TIMEOUT))
            .build();
        let from = from.parse().map_err(|e| anyhow::anyhow!("EMAIL_FROM: {e}"))?;
        Ok(Self { transport, from })
    }

    pub async fn send(&self, to: &str, subject: &str, body: String) -> Result<(), String> {
        let to: Mailbox = to.parse().map_err(|e| format!("bad address: {e}"))?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body)
            .map_err(|e| e.to_string())?;
        self.transport.send(message).await.map(|_| ()).map_err(|e| e.to_string())
    }
}

/// Lowercased, trimmed address if it looks like one an SMTP server accepts.
pub fn normalize(raw: &str) -> Option<String> {
    let email = raw.trim().to_lowercase();
    if email.len() > 254 || email.chars().any(char::is_whitespace) {
        return None;
    }
    let (local, domain) = email.split_once('@')?;
    if local.is_empty() || !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.')
    {
        return None;
    }
    email.parse::<lettre::Address>().ok()?;
    Some(email)
}

pub fn signin_body(link: &str, code: &str) -> String {
    format!(
        "Someone asked to sign in to Screeners with this address.\n\n\
         If it was you, open this link within {LINK_MINUTES} minutes:\n{link}\n\n\
         Or type this code where you asked for it: {code}\n\n\
         If it was not you, ignore this email. Nothing changes until the link or code is used.\n"
    )
}

pub fn verify_body(link: &str, code: &str) -> String {
    format!(
        "Someone asked to use this address for signing in to a Screeners account.\n\n\
         If it was you, open this link within {LINK_MINUTES} minutes:\n{link}\n\n\
         Or type this code in the account settings: {code}\n\n\
         If it was not you, ignore this email. The address is not added unless the link or code is used.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_normalized_and_checked() {
        assert_eq!(normalize("  Ada@Example.COM ").as_deref(), Some("ada@example.com"));
        for bad in ["", "ada", "ada@", "@example.com", "ada@example", "a b@example.com", "ada@.com"]
        {
            assert!(normalize(bad).is_none(), "{bad}");
        }
        assert!(normalize(&format!("{}@example.com", "a".repeat(250))).is_none());
    }

    #[test]
    fn bodies_carry_the_link_and_code() {
        let body = signin_body("https://s.example/?signin=abc", "123456");
        assert!(body.contains("https://s.example/?signin=abc") && body.contains("123456"));
        assert!(verify_body("https://s.example/?verify=x", "654321").contains("654321"));
    }

    #[tokio::test]
    async fn a_bad_url_is_reported() {
        assert!(Mailer::new("not a url", "Screeners <a@b.c>").is_err());
        assert!(Mailer::new("smtp://localhost:2525", "not an address").is_err());
    }
}
