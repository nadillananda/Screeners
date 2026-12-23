# 0001. Terms check before any research

| | |
|---|---|
| Author | @nadillananda (with Claude) |
| Date | 2026-12-23 |
| REA version | not used for this note |
| Status | Reviewed |

## Question

Our research rules (PRD section 5.1) say to read a site's terms before any
session and to skip any step those terms do not allow. Which reference sites
can we study, and how?

## What we found

| # | Site | Finding | Confidence |
|---|---|---|---|
| 1 | TradingView | Section 12 of its Terms of Service says that, without written consent, you must not (a) use robots, scrapers or other automated means to access or copy anything from the service, (b) reverse engineer it or try to derive its non-public interfaces, or (d) use it to build a competing product, including by replicating its features, functions or user interface. | Confirmed, read on the policies page |
| 2 | CoinGlass | Its Terms of Service forbid copying or redistributing its data, using the data commercially, and scraping or bulk extraction. They name "data, charts, indicators, text and interface" as its intellectual property. They do not forbid ordinary visits. | Confirmed, read on the terms page |

## Decisions

- **TradingView is out of scope for research.** No REA captures, no
  automated browsing, no copying of its UI, names or layout. Screeners
  stays an independent product. Features that are common across trading
  tools (candlestick charts, trend lines, Fibonacci levels, RSI) come from
  general technical-analysis practice, not from any one product.
- **CoinGlass may be visited as a normal user** to note general usability
  patterns in our own words. No data is collected, no captures are kept,
  and nothing from its interface is copied.
- **REA is used on our own app**, where nothing stops us, to check things
  like DOM size and update traffic.

## Requirements for Screeners

- R1. Research notes cite which site was observed and confirm the terms
  check was done.
- R2. The README, PRD and disclaimer describe Screeners as independent and
  do not claim to replicate any product.

## Links

- PRD section 5 (research process)
- ADR 0005 (clean-room research)
