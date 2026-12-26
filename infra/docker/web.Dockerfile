# syntax=docker/dockerfile:1

# ---- build ----
FROM node:26-alpine AS build
WORKDIR /web
RUN npm install --global pnpm@11.20.0
COPY web/package.json web/pnpm-lock.yaml ./
RUN --mount=type=cache,target=/root/.local/share/pnpm/store \
    pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

# ---- runtime ----
# Caddy serves the static app and proxies /api and /ws to the server.
FROM caddy:2-alpine
COPY infra/caddy/Caddyfile /etc/caddy/Caddyfile
COPY --chmod=755 infra/caddy/start.sh /usr/local/bin/start-site
COPY --from=build /web/dist /srv
EXPOSE 8080
# Serves PUBLIC_URL's host with HTTPS, or :8080 locally (see start.sh).
CMD ["/usr/local/bin/start-site"]
