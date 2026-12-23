# 0008. Watchlist, drawings and chart settings live in the browser for now

Status: Accepted, 2026-12-23

## Context

People want stars, drawings and chart settings to stick around. Accounts
(passkeys, PRD F8) are not built yet.

## Decision

Keep these in `localStorage`, scoped per viewer, with every access wrapped
so the app still works when storage is blocked:

- `screeners.watchlist`: starred pair ids, at most 300
- `screeners.drawings.<pair id>`: drawings for one coin
- `screeners.chart.prefs`: timeframe, chart type, scale, indicators, magnet,
  drawing style
- `screeners.hiddenColumns`, `screeners.theme`, `screeners.palette`

Shared screens are the exception: they go to PostgreSQL because other
people need to open them.

## Consequences

- Nothing to migrate on the server when accounts arrive; the client uploads
  its local data once after the first sign-in.
- Clearing site data loses drawings. The UI says drawings are saved in this
  browser.
