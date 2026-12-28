# 0020. Rows as patches: only shown and changed fields

Status: Accepted, 2026-12-28. Refines 0004.

## Context

Every row update sent the whole row: about 14 named fields, most of them
unchanged. PRD 0.4 adds more than a dozen columns, which would roughly
double each update. Most people show a handful of columns, and a price
tick changes only a few values.

## Decision

- **The screen lists its columns.** `Screen.columns` names the optional
  fields the client shows. Identity, price, 24h change, 24h volume, the
  stale flag and the update time always go out. An empty list means all.
- **Rows are patches.** `snapshot` rows and `delta` upserts are `RowPatch`
  values: the id plus fields. A missing field keeps its value; `null`
  clears one (an indicator that lost its data).
- **Deltas carry only changes, without per-client copies.** Each snapshot
  keeps the previous snapshot's rows, shared by every client. A client that
  saw that snapshot holds exactly its version of each row, so the server
  sends only the fields that differ. A client that missed a snapshot (a
  slow connection) gets the changed rows in full.
- **Moving or resizing a column does not resubscribe.** The client sorts
  the column list and keeps the same screen object when the list is
  unchanged.

## Consequences

- Updates shrink to the few values that changed, and new columns cost
  nothing for clients that do not show them.
- Showing a hidden column resubscribes and sends a fresh snapshot.
- `RowPatch` mirrors `Row`. A test fails if a row field is missing from it.
