/** Drawing tool definitions and the stored drawing format. */

export type ToolKind =
  | 'trend'
  | 'ray'
  | 'extended'
  | 'arrow'
  | 'hline'
  | 'hray'
  | 'vline'
  | 'cross'
  | 'channel'
  | 'regression'
  | 'pitchfork'
  | 'rect'
  | 'ellipse'
  | 'triangle'
  | 'fib'
  | 'fibext'
  | 'measure'
  | 'long'
  | 'short'
  | 'avwap'
  | 'text'
  | 'pricelabel'

export type Tool = 'cursor' | ToolKind

/** A point in chart space: bar open time (Unix seconds) and price. */
export interface Anchor {
  time: number
  price: number
}

export interface Drawing {
  id: string
  kind: ToolKind
  anchors: Anchor[]
  color: string
  width: number
  text?: string
  locked?: boolean
  /** Hidden from the chart but kept (object list). */
  hidden?: boolean
}

export interface ToolInfo {
  kind: ToolKind
  label: string
  /** Clicks needed to place it. Long, short and text are placed with one. */
  points: number
  hint: string
  group: 'Lines' | 'Shapes' | 'Measure' | 'Notes'
}

export const TOOLS: readonly ToolInfo[] = [
  { kind: 'trend', label: 'Trend line', points: 2, hint: 'Click two points', group: 'Lines' },
  {
    kind: 'ray',
    label: 'Ray',
    points: 2,
    hint: 'Click the start, then the direction',
    group: 'Lines',
  },
  {
    kind: 'extended',
    label: 'Extended line',
    points: 2,
    hint: 'Click two points; the line runs both ways',
    group: 'Lines',
  },
  {
    kind: 'arrow',
    label: 'Arrow',
    points: 2,
    hint: 'Click the start, then where it points',
    group: 'Lines',
  },
  {
    kind: 'hline',
    label: 'Horizontal line',
    points: 1,
    hint: 'Click a price level',
    group: 'Lines',
  },
  {
    kind: 'hray',
    label: 'Horizontal ray',
    points: 1,
    hint: 'Click where the level starts',
    group: 'Lines',
  },
  { kind: 'vline', label: 'Vertical line', points: 1, hint: 'Click a bar', group: 'Lines' },
  {
    kind: 'cross',
    label: 'Cross line',
    points: 1,
    hint: 'Click a point for a horizontal and a vertical line through it',
    group: 'Lines',
  },
  {
    kind: 'channel',
    label: 'Parallel channel',
    points: 3,
    hint: 'Click two points, then the channel width',
    group: 'Lines',
  },
  {
    kind: 'regression',
    label: 'Regression channel',
    points: 2,
    hint: 'Click the first and the last bar to fit a trend through',
    group: 'Lines',
  },
  {
    kind: 'pitchfork',
    label: 'Pitchfork',
    points: 3,
    hint: 'Click the pivot, then the two swing points',
    group: 'Lines',
  },
  {
    kind: 'rect',
    label: 'Rectangle',
    points: 2,
    hint: 'Click two opposite corners',
    group: 'Shapes',
  },
  {
    kind: 'ellipse',
    label: 'Ellipse',
    points: 2,
    hint: 'Click two opposite corners of the box around it',
    group: 'Shapes',
  },
  {
    kind: 'triangle',
    label: 'Triangle',
    points: 3,
    hint: 'Click three corners',
    group: 'Shapes',
  },
  {
    kind: 'fib',
    label: 'Fibonacci retracement',
    points: 2,
    hint: 'Click the swing start, then the swing end',
    group: 'Measure',
  },
  {
    kind: 'fibext',
    label: 'Fibonacci extension',
    points: 3,
    hint: 'Click the swing start, the swing end, then the pullback',
    group: 'Measure',
  },
  {
    kind: 'measure',
    label: 'Measure',
    points: 2,
    hint: 'Click two points to see the change',
    group: 'Measure',
  },
  {
    kind: 'long',
    label: 'Long position',
    points: 1,
    hint: 'Click the entry; drag the target and stop',
    group: 'Measure',
  },
  {
    kind: 'short',
    label: 'Short position',
    points: 1,
    hint: 'Click the entry; drag the target and stop',
    group: 'Measure',
  },
  {
    kind: 'avwap',
    label: 'Anchored VWAP',
    points: 1,
    hint: 'Click the bar to start the volume-weighted average from',
    group: 'Measure',
  },
  {
    kind: 'text',
    label: 'Text note',
    points: 1,
    hint: 'Click where the note goes',
    group: 'Notes',
  },
  {
    kind: 'pricelabel',
    label: 'Price label',
    points: 1,
    hint: 'Click a point to pin its price',
    group: 'Notes',
  },
]

export function toolInfo(kind: ToolKind): ToolInfo {
  return TOOLS.find((t) => t.kind === kind) ?? (TOOLS[0] as ToolInfo)
}

/** Retracement levels. 0 sits at the swing end, 1 at the swing start. */
export const FIB_LEVELS = [0, 0.236, 0.382, 0.5, 0.618, 0.786, 1, 1.618]

/** Extension levels, as multiples of the first swing added to the pullback. */
export const FIB_EXT_LEVELS = [0, 0.618, 1, 1.272, 1.618, 2, 2.618]

/** Fib extension price: the swing `start -> end` repeated from `pullback`. */
export function fibExtPrice(start: number, end: number, pullback: number, level: number): number {
  return pullback + (end - start) * level
}

/** Least-squares line through points, with the spread of points around it. */
export function linearFit(points: readonly { x: number; y: number }[]) {
  const n = points.length
  if (n < 2) return null
  let sx = 0
  let sy = 0
  let sxx = 0
  let sxy = 0
  for (const p of points) {
    sx += p.x
    sy += p.y
    sxx += p.x * p.x
    sxy += p.x * p.y
  }
  const denom = n * sxx - sx * sx
  if (denom === 0) return null
  const slope = (n * sxy - sx * sy) / denom
  const intercept = (sy - slope * sx) / n
  let sq = 0
  for (const p of points) sq += (p.y - (intercept + slope * p.x)) ** 2
  return { slope, intercept, stdev: Math.sqrt(sq / n) }
}

/**
 * Volume-weighted average of the typical price from the bar at `from`
 * onward. Returns one value per bar from there.
 */
export function anchoredVwap(
  bars: readonly { high: number; low: number; close: number; volume: number }[],
  from: number,
): number[] {
  const out: number[] = []
  let pv = 0
  let vol = 0
  for (let i = Math.max(0, from); i < bars.length; i++) {
    const b = bars[i]
    if (!b) break
    pv += ((b.high + b.low + b.close) / 3) * b.volume
    vol += b.volume
    out.push(vol > 0 ? pv / vol : b.close)
  }
  return out
}

export const DRAWING_COLORS = ['#4c9dff', '#f5a524', '#35c98a', '#f2646f', '#c084fc', '#e6edf3']

export function newId(): string {
  // randomUUID only exists in secure contexts; plain http on a LAN has none.
  return (
    globalThis.crypto?.randomUUID?.() ??
    `d${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`
  )
}

/** Fib level price: level 0 at the end anchor, 1 at the start anchor. */
export function fibPrice(start: number, end: number, level: number): number {
  return end + (start - end) * level
}

/** Price on the line through `a` and `b` at time `t` (data space). */
export function priceOnLine(a: Anchor, b: Anchor, t: number): number {
  if (b.time === a.time) return a.price
  return a.price + ((b.price - a.price) * (t - a.time)) / (b.time - a.time)
}

/** Second channel line, offset so it passes through the third anchor. */
export function channelOffset(a: Anchor, b: Anchor, c: Anchor): number {
  return c.price - priceOnLine(a, b, c.time)
}

/** Reward to risk for a long or short position drawing. */
export function riskReward(entry: number, target: number, stop: number): number | null {
  const risk = Math.abs(entry - stop)
  return risk === 0 ? null : Math.abs(target - entry) / risk
}
