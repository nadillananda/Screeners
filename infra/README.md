# Deployment

The reference deployment is one machine running `compose.yaml`: Caddy in
front, the Rust server, and PostgreSQL with TimescaleDB.

## Single server with HTTPS

1. Point a DNS record at the machine.
2. In `.env`:

   ```bash
   POSTGRES_PASSWORD=<long random letters and digits>
   PUBLIC_URL=https://screeners.example.com
   ```

   `PUBLIC_URL` is the one address setting. It must be the exact address
   people open:
   - Caddy serves that host and gets its TLS certificate.
   - Passkeys are bound to that host name, so changing the domain later
     means users have to make new passkeys.
   - Web Push needs it to be https, and uses it as the contact address for
     push services unless `VAPID_SUBJECT` is set.
   - Sign-in emails and webhook payloads link there, and API writes and
     `/ws` are accepted from that origin.

   Email sign-in is optional. To turn it on, add `SMTP_URL` (for example
   `smtps://user:password@smtp.example.com:465`) and, if you like,
   `EMAIL_FROM`.

   If TLS ends somewhere in front of Caddy (a load balancer or a tunnel),
   also set `SITE_ADDRESS=:8080` so Caddy keeps serving plain HTTP.

3. Publish ports 80 and 443 for the `web` service instead of 8080. A
   `compose.override.yaml` keeps your change out of git:

   ```yaml
   services:
     web:
       ports: !override
         - "80:80"
         - "443:443"
         - "443:443/udp"
   ```

4. `docker compose up -d --build`

Caddy gets and renews the certificate on its own and stores it in the
`caddy-data` volume.

## Hardening already in place

- Containers run with `no-new-privileges`, all Linux capabilities dropped
  (Caddy gets back only `NET_BIND_SERVICE`) and a read-only root filesystem.
- The server image is distroless and runs as a non-root user.
- PostgreSQL is only published on `127.0.0.1`. Remove that port mapping on a
  public server if you do not need host access.
- The server trusts `X-Forwarded-For` only because Caddy sits in front of it
  (`TRUST_PROXY=true`). Turn that off if you expose the server directly.
- State-changing API calls must come from the site's own origin, sign-up
  and sign-in have a stricter per-IP limit, and alert webhooks can only
  reach public https addresses.

## Backups

```bash
docker compose exec -T db pg_dump -U screeners -Fc screeners > screeners-$(date +%F).dump
```

Run it daily from cron and copy the file off the machine. Restore with
`pg_restore -U screeners -d screeners --clean <file>`.

## Health checks

- `GET /healthz`: the process is up.
- `GET /readyz`: at least one feed is connected and the database answers.
  Returns 503 otherwise, with a JSON body saying which part is down.

## Upgrades

```bash
git pull
docker compose up -d --build
```

Migrations run on server start.
