# 0003. Charting tools traders expect

| | |
|---|---|
| Author | @nadillananda (with Claude) |
| Date | 2026-12-23 |
| Sources | General technical-analysis practice and the original definitions of each indicator |
| Status | Reviewed |

## Question

Which chart tools does a crypto screener need so people can check a setup
without leaving for another app?

## Findings

These tools appear in nearly every charting package and in trading
textbooks. They are not tied to any one product.

**Timeframes:** 1m, 5m, 15m, 30m, 1h, 4h, 1D, 1W.

**Chart types:** candles, hollow candles, OHLC bars, line, area, Heikin
Ashi.

**Price scale:** linear, logarithmic, percent.

**Indicators**

| Indicator | Where | Definition used |
|---|---|---|
| Volume | Price pane, bottom | Bar volume, colored by up or down close |
| SMA, EMA, WMA | Price pane | Standard; EMA seeded with the SMA, smoothing 2 / (n + 1) |
| Bollinger Bands | Price pane | SMA ± k population standard deviations (Bollinger) |
| VWAP | Price pane | Typical price weighted by volume, reset daily, weekly or monthly (UTC) |
| Parabolic SAR | Price pane | Wilder's step and maximum acceleration |
| RSI | Own pane | Wilder's smoothing, 30/50/70 guides |
| MACD | Own pane | EMA(fast) − EMA(slow), signal EMA, histogram (Appel) |
| Stochastic | Own pane | %K smoothed, %D = SMA of %K (Lane), 20/80 guides |
| ATR | Own pane | Wilder's average true range |
| OBV | Own pane | Running total of signed volume (Granville) |
| CCI | Own pane | (TP − SMA(TP)) / (0.015 × mean deviation) (Lambert) |

**Drawing tools:** trend line, ray, extended line, horizontal line,
horizontal ray, vertical line, parallel channel, rectangle, Fibonacci
retracement, measure (price change, percent, bars, time), long and short
position (target, stop, reward to risk), text note.

**Drawing workflow:** magnet snapping to open, high, low or close; select,
move and resize; color and line width; lock one or all; hide all; remove
all; undo and redo; drawings saved per coin and shared across timeframes.

## Requirements for Screeners

- R1. Indicator math has unit tests. RSI, EMA, SMA and ATR use the same
  definitions as `screeners-core` and the same reference values, so the
  chart and the table agree. **Done.**
- R2. Every tool listed above. **Done.**
- R3. Drawings stored per coin in the browser until accounts exist. **Done.**
- R4. Keyboard: Esc cancels, Delete removes, Ctrl or Cmd+Z undoes, letter
  keys pick common tools (T, H, R, F, M, N). **Done.**
- R5. Live updates while the chart is open, older history loads on scroll,
  gaps reload after a reconnect. **Done.**

## Links

- PRD F6
- ADR 0006 (chart library and drawing layer)
