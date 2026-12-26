# 0017. Email sign-in as a fallback to passkeys

Status: Accepted, 2026-12-26. Extends 0010.

## Context

Accounts use passkeys only (0010). Someone who loses every passkey loses
the account, and a browser without passkey support cannot sign in at all.
The PRD lists an email link as the fallback.

## Decision

- **A fallback, not a second front door.** Accounts are still created with
  a passkey. A signed-in user can add one email address; it is saved only
  after they type the 6-digit code (or open the link) sent to it.
- **Signing in by email.** Asking for a link always gets the same answer,
  whether or not an account uses the address, and the email goes out in the
  background so the reply takes the same time either way. The email holds a
  link and a code; either one signs in once.
- **Tokens.** 256 random bits per link, stored only as a SHA-256 hash, valid
  for 15 minutes, used once. The code is hashed with its token's hash, and a
  token stops working after five wrong codes.
- **Limits.** Three emails per address per 15 minutes, counted in memory
  for every address (so the limit does not reveal which addresses have
  accounts), on top of the per-IP sign-in limit.
- **Links point at `PUBLIC_URL`,** never at the request's Host header, so a
  forged Host cannot make the server email someone a link to another site.
  The browser takes the token out of the address bar as soon as it reads it.
- **Off unless configured.** Without `SMTP_URL` the option does not appear.
  Sending uses lettre over rustls; `EMAIL_FROM` sets the sender.

## Consequences

- The account now holds an email address if the user adds one, used only
  for signing in. Removing it, or deleting the account, deletes it.
- Anyone who controls the mailbox can sign in, so the settings page says it
  is a backup and the user decides whether to add it.
- Local testing uses Mailpit (`docker compose --profile mail`), which
  catches every message and shows it on port 8025.
