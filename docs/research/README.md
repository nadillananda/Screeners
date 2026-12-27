# Research playbook

How we study a feature with [REA](https://github.com/morluto/rea) and turn
what we see into a spec. Read section 5 of the [PRD](../PRD.md) first. The
ground rules there are not optional.

## Status

| Note | Topic |
|---|---|
| [0001](notes/0001-terms-check.md) | Terms check: TradingView is out of scope, CoinGlass may be visited as a normal user |
| [0002](notes/0002-market-table-patterns.md) | Market table patterns that help people scan |
| [0003](notes/0003-charting-tools.md) | Charting tools traders expect |
| [0004](notes/0004-our-app-with-rea.md) | Our own app measured with REA |
| [0005](notes/0005-full-charting-feature-gaps.md) | What a full charting app offers, and what Screeners lacked |
| [0006](notes/0006-market-data-sources.md) | Market data sources beyond spot exchanges: terms, limits, reachability |

**Always start with a terms check.** The recipes below only apply to
software whose terms allow it, and to our own app. For TradingView the
answer is no (see note 0001 and ADR 0006).

## Before you start

- Read the target's current terms of use. If they do not allow a step
  below, skip it. If they forbid building a competing product, stop there.
- Use your own account in your own browser. Never use someone else's login,
  shared accounts, or anything that gets around a paywall or bot check.
- Keep all captures outside this repository, for example in
  `~/screeners-research/`. `.gitignore` blocks `*.har`, `*.saz` and
  `research-captures/` as a second line of defense.

## Setup

```bash
# From a folder outside this repo
npx rea-agents setup
```

Pick your coding agent, approve the plan and restart the agent. Then start a
Chrome-family browser with a debugging port:

```bash
# macOS example, separate profile so your normal browsing stays out of it
/Applications/Google\ Chrome.app/Contents/MacOS/Google\ Chrome \
  --remote-debugging-port=9333 \
  --user-data-dir="$HOME/screeners-research/chrome-profile"
```

Open the page you want to study by hand. Our own app (for example
`http://localhost:8080`) is always fair game.

## Session recipes

Ask your agent in plain language. These are the REA tools it will use.

### 1. Layout and controls

> List the browser targets on port 9333. Inspect the screener tab with
> summary detail. Give me the column headers, the filter controls and how
> they are grouped, using the accessibility tree.

Tools: `list_browser_targets`, `inspect_web_page`, then
`inspect_analysis_view` with `{"kind":"web-page","collection":"accessibility"}`.

### 2. How filters behave

> Start a 60 second observation window on the screener tab. I will add an
> RSI filter, change it, and remove it. Then tell me what navigations and
> URL changes happened.

Tool: `observe_web_session`.

### 3. Update cadence and payload size

> Inspect the screener tab again and summarize the WebSocket frames:
> how many per second, typical sizes, and whether sizes look like full
> tables or small changes.

Tool: `inspect_web_page` (network and WebSocket frame metadata). For more
detail, record a HAR in DevTools and run:

```bash
rea inspect-web-network-capture "$HOME/screeners-research/session.har" har --json
```

We only care about timing and size patterns. Do not copy message formats,
field names or endpoint paths into notes.

### 4. Rendering under load

> Inspect the tab while the table is scrolled to the middle. How many row
> elements are in the DOM compared to the number of results shown?

This tells us whether rows are virtualized and roughly how many are kept.

### 5. Reconnects and slow networks

> Observe the session for 90 seconds. I will throttle the network to Slow
> 3G, then go offline for 20 seconds, then back online.

Write down what the user sees: stale markers, spinners, whether the table
keeps its scroll position.

## Writing the note

1. Copy [TEMPLATE.md](TEMPLATE.md) to `notes/NNNN-short-name.md`.
2. Describe behavior from the user's side. "Changing a filter updates the
   table in well under a second" is a good finding. A function name or a
   JSON key from their bundle is not.
3. For each finding, say which REA tool showed it and how sure you are.
4. End with requirements for our app, numbered so issues can link to them.
5. Open a PR labeled `research`. Someone else picks up the implementation.
6. Delete your local captures once the note is merged.
