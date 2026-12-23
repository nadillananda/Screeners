# 0004. Our own app measured with REA

| | |
|---|---|
| Author | @nadillananda (with Claude) |
| Date | 2026-12-23 |
| REA version | 7.2.0 (`npx rea-agents`, Node 24.24) |
| Browser | Headless Chrome, 1440 x 900, separate profile |
| Target | Our local build at `http://localhost:8088` |
| Status | Reviewed |

## Question

Do the screener and chart stay light in the browser, and how much does the
live stream send?

## How

1. Start a headless Chrome with a debugging port and a throwaway profile.
2. `rea list-browser-targets http://127.0.0.1:9444`
3. `rea inspect-web-page http://127.0.0.1:9444 <target> --observation-ms 5000 --detail summary --evidence_output <file>`
4. For message sizes, a short script subscribed to the default screen over
   `/ws` for 20 seconds and counted bytes per message type. REA attaches to
   the page, and our socket lives in a Web Worker, so it does not show up in
   the page capture (which is the point of the worker).

Captures stayed on the researcher's machine, per our rules.

## What we observed

| # | Finding | Source | Confidence |
|---|---|---|---|
| 1 | Screener page with 100 matching rows: 1,078 DOM nodes, 1,160 accessibility nodes. Only visible rows are rendered. | `inspect_web_page` | Confirmed |
| 2 | Chart page: 1,890 to 1,958 DOM nodes over two runs, most of them the coin list in the side panel; the chart itself is canvas. | `inspect_web_page` | Confirmed |
| 3 | No WebSocket on the page target; it runs in the worker, off the main thread. | `inspect_web_page` | Confirmed |
| 4 | The chart code is a separate script loaded only when a chart opens (2 scripts on the chart page, 1 on the screener). | `inspect_web_page` | Confirmed |
| 5 | Default screen (100 rows), two runs of 20 s: one 25 KB snapshot, then deltas at about 3.9 per second averaging 2.0 to 2.2 KB (max 8.4 KB), about 8 to 9 KB/s per viewer. Summary messages: 310 bytes every 2 seconds. | Socket script | Confirmed |

## What we did not check

- Memory use over hours of running.
- Low-end phones.

## Requirements for Screeners

- R1. Keep table virtualization; the DOM stays near 1,000 nodes whatever
  the number of matches. **Holds.**
- R2. Consider virtualizing the chart side panel if it grows past a few
  hundred rows.
- R3. At about 9 KB/s per viewer, 5,000 viewers on one node is about 44 MB/s
  of outgoing traffic. Worth a per-tick cache for identical screens and
  compression tests before the PRD load target (M5).
