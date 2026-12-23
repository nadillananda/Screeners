/** Drawing tool definitions and the stored drawing format. */

export type ToolKind =
  | 'trend'
  | 'ray'
  | 'extended'
  | 'hline'
  | 'hray'
  | 'vline'
  | 'rect'
  | 'channel'
  | 'fib'
  | 'measure'
  | 'long'
  | 'short'
  | 'text'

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
    kind: 'channel',
    label: 'Parallel channel',
    points: 3,
    hint: 'Click two points, then the channel width',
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
    kind: 'fib',
    label: 'Fibonacci retracement',
    points: 2,
    hint: 'Click the swing start, then the swing end',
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
    kind: 'text',
    label: 'Text note',
    points: 1,
    hint: 'Click where the note goes',
    group: 'Notes',
  },
]

export function toolInfo(kind: ToolKind): ToolInfo {
  return TOOLS.find((t) => t.kind === kind) ?? (TOOLS[0] as ToolInfo)
}

/** Retracement levels. 0 sits at the swing end, 1 at the swing start. */
export const FIB_LEVELS = [0, 0.236, 0.382, 0.5, 0.618, 0.786, 1, 1.618]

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
