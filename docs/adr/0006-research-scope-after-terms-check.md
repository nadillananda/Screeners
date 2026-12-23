# 0006. Research scope after the terms check

Status: Accepted, 2026-12-23. Narrows [0005](0005-clean-room-research.md).

## Context

ADR 0005 planned to study TradingView's screener with REA in a clean-room
process. Before the first session we read TradingView's Terms of Service, as
our own rules require. Section 12 forbids, without written consent, using
automated means to access or copy anything from the service, reverse
engineering it, and using it to build a competing product, including by
replicating its features, functions or user interface. See research note
[0001](../research/notes/0001-terms-check.md).

## Decision

- We do not study TradingView at all: no REA captures, no automated
  browsing, no copying of its interface, names or layout.
- Screeners is described as an independent product everywhere (README, PRD,
  disclaimer). It does not claim to replicate any other product.
- Features that are common across trading software (candlestick charts,
  trend lines, Fibonacci levels, RSI and the like) are built from general
  technical-analysis practice and the original indicator definitions.
- Other sites are used as references only when their terms allow it, and
  only by looking at them as an ordinary visitor. Observations are written
  as general patterns in our own words.
- REA is used on our own software, where nothing restricts it, to check
  behavior such as DOM size and update traffic.

## Consequences

- Less detailed input than a full capture study, but no legal risk for the
  project or its contributors.
- The research playbook stays, with a terms check as its first step.
