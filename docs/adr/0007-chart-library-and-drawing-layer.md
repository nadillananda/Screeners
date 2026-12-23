# 0007. Chart library and our own drawing layer

Status: Accepted, 2026-12-23

## Context

The coin page needs a fast candlestick chart with several panes, live
updates, history that loads as you scroll back, and drawing tools.

## Options

| Option | Good | Bad |
|---|---|---|
| Lightweight Charts v5 (Apache-2.0) | Small, canvas based, multi-pane, a primitive API for custom layers | No drawing tools or indicators built in |
| A full charting suite under a commercial license | Everything built in | License terms, size, and it is not open source |
| Write a chart engine from scratch | Full control | Months of work before it matches the basics |

## Decision

- Lightweight Charts v5 for rendering, scales, panes and the crosshair.
  Its attribution logo stays on, as its license notice asks.
- Our own drawing layer, implemented as one series primitive that paints
  every drawing. Each drawing turns into a pixel-space shape that is used
  both for painting and for hit testing.
- Indicator math in TypeScript, tested against the same reference values as
  the Rust core so the chart and the table agree.
- All chart code goes through one `ChartController` class; React components
  never call the library directly.

## Consequences

- Drawing anchors are stored as (bar time, price), so drawings survive
  timeframe changes and older history loading.
- New drawing tools are a model entry, a shape builder and an icon.
