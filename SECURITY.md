# Security Policy

## Reporting a problem

Please do not open a public issue for security problems.

Use GitHub's private vulnerability reporting on this repository
(Security tab, then "Report a vulnerability"). Include:

- what you found and where (file, endpoint, version or commit)
- steps to reproduce
- what an attacker could do with it

We aim to reply within 3 working days and to ship a fix for high-severity
issues within 14 days. We will credit you in the release notes unless you
ask us not to.

## Supported versions

Only the latest release and the `main` branch get security fixes while the
project is below 1.0.

## Scope

In scope: the server, the web client, the Docker images and the default
Caddy and Compose configuration in this repository.

Out of scope: exchange APIs, third-party services, and self-hosted instances
running modified code or configuration.

## What we already do

See section 12 of the [PRD](docs/PRD.md#12-security-and-privacy) for the
security baseline: CSP and security headers, WebSocket origin checks,
per-IP limits, bounded screen work, non-root distroless containers,
`cargo deny`, CodeQL and Dependabot.
