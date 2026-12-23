# 0005. Clean-room research with REA

Status: Accepted, 2026-12-23

## Context

The product is modeled on how TradingView's screener behaves. We want to
learn from it without copying code, assets or data, and without breaking its
terms of use.

## Decision

- Research uses REA's passive web tools (`inspect_web_page`,
  `observe_web_session`, `inspect_web_network_capture`) on the researcher's
  own browser session.
- Raw captures never enter the repository. The only thing committed is a
  behavior note written in our own words from `docs/research/TEMPLATE.md`.
- The person who writes a note does not implement it in the same pull
  request.
- The shipped app never contacts TradingView.

## Consequences

- Research is slower than reading someone's source, and some details will be
  guesses. Notes must mark what is confirmed and what is not.
- Reviewers reject any PR that includes captured scripts, HAR files,
  screenshots of TradingView, or names and copy lifted from its UI.
