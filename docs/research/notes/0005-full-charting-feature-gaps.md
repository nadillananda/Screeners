# 0005. What a full charting app offers, and what Screeners lacked

| | |
|---|---|
| Author | @nadillananda (with Claude) |
| Date | 2026-12-26 |
| Sources | General knowledge of full charting apps and of trading practice; the original definition of each indicator. No product was opened, captured or automated for this note. |
| Status | Reviewed |

## Question

The owner asked for the chart to cover what traders get from a full
charting app such as TradingView. Which features does a full charting app
usually have that our chart (note 0003) did not, and which of them should
we build?

TradingView's terms rule out studying its service (note 0001, ADR 0006),
so this note does not describe how TradingView looks or works. It lists
feature categories that most full charting apps share, which any trader
who has used two or three of them would name. Each one we build comes from
its public definition and gets our own design.

## Findings

| Area | Common in full charting apps | Screeners before | Now |
|---|---|---|---|
| Chart types | Candles, hollow, bars, Heikin Ashi, line, line with markers, step line, area, baseline, columns; also Renko, Kagi, point and figure, line break | First six | All ten time-based types. Bar-count types (Renko and the rest) left out, see below |
| Price scale | Linear, log, percent, indexed to 100, flip upside down, auto-fit | Linear, log, percent | Adds indexed to 100 and flip |
| Indicators | Dozens to hundreds; trend, momentum, volatility, volume, support and resistance, volume profile | 13 | 27: adds Hull MA, VWMA, SuperTrend, Keltner, Donchian, pivot points, volume profile of the visible range, ADX/DMI, Stochastic RSI, MFI, Williams %R, rate of change, Aroon, Chaikin Money Flow |
| Drawing tools | Lines, rays, arrows, crosses, channels, regression channels, pitchforks, shapes, Fibonacci retracement and extension, measures, position tools, anchored VWAP, notes and price labels | 13 | 22: adds arrow, cross line, regression channel, pitchfork, ellipse, triangle, Fibonacci extension, anchored VWAP, price label |
| Drawing workflow | Tool groups in fly-out menus, a list of every drawing with show, lock and delete, duplicate, magnet, lock all, hide all, undo | Flat toolbar, magnet, lock and hide all, undo | Grouped fly-out menus, a drawings list with per-drawing show, lock and delete, duplicate (Ctrl or Cmd + D) |
| Alerts from the chart | Set an alert at a drawn price level | None (alerts came from screens only) | A horizontal line, cross line or price label becomes a price alert, delivered like other alerts, including Web Push |
| Replay | Pick a past bar, then play the chart forward bar by bar | None | Replay with step back and forward, play and pause, and 1 to 10 bars a second |
| Display settings | Time zone, grid, crosshair snapping, last price line, countdown to the bar close, symbol watermark | Fixed | All of these, saved with the chart settings |
| Keyboard | Letter keys for tools, a shortcut list | Six tool keys | Twelve tool keys, replay keys, and a list on `?` |
| Layouts | Several charts side by side with synced symbol, time and crosshair | One chart | One, two side by side, two stacked or four; the others follow the main coin on their own timeframes or show any coin, and their crosshairs follow the main chart |
| Compare | Another symbol drawn over the chart in percent | None | Up to three coins drawn over the chart; the scale switches to percent while they are shown |

## What we did not build, and why

- **Renko, Kagi, point and figure, line break.** These draw a new box only
  when price moves far enough, so their bars do not line up with time.
  Drawings here are stored by bar time, and they would land in the wrong
  place on those charts.
- **Ichimoku.** Two of its lines are drawn 26 bars ahead of the last bar,
  which needs empty future bars on the time axis. Not supported cleanly by
  the chart library yet.
- **Gann tools, Elliott wave and harmonic pattern tools, freehand brush.**
  Used by fewer people; each needs its own placement rules.
- **Alerts on sloped lines.** The alert engine checks screens; a level that
  moves with time needs its own kind of alert.
- **A scripting language.** Still a non-goal.

## Requirements for Screeners

- R1. Every new indicator has tests: hand-worked values where they are short,
  and properties that must hold (ranges, behavior on a steady trend) where
  they are not. **Done** (`indicators/extra.test.ts`).
- R2. Every new drawing tool has shape and hit tests, including clicks inside
  filled shapes. **Done** (`drawings/drawings.test.ts`).
- R3. A price alert from a line uses the existing alert engine: a screen with
  one coin and one price condition, entering only. **Done.**
- R4. Replay never changes stored data or drawings; leaving it shows the live
  chart again. **Done.**
- R5. Multi-chart layouts and compare lines share one connection: the
  browser asks for every feed it needs in one message (ADR 0016). **Done.**

## Links

- PRD F6
- Research note 0003 (the first round of chart tools)
- ADR 0006 (research scope after the terms check)
