import type { Interval } from '../../lib/protocol/Interval'

/** One candle in chart units: `time` is the bar open time in Unix seconds. */
export interface Bar {
  time: number
  open: number
  high: number
  low: number
  close: number
  volume: number
}

export type ChartType =
  | 'candles'
  | 'hollow'
  | 'bars'
  | 'heikin'
  | 'line'
  | 'linemarkers'
  | 'stepline'
  | 'area'
  | 'baseline'
  | 'columns'
export type ScaleMode = 'normal' | 'log' | 'percent' | 'indexed'

/** How many charts the chart page shows, and how they are arranged. */
export type LayoutMode = '1' | '2h' | '2v' | '4'

/** A chart next to the main one: its own timeframe, and its own coin or the main one's. */
export interface LayoutCell {
  /** `null` follows the main chart's coin. */
  pairId: string | null
  interval: Interval
}

export interface ChartLayout {
  mode: LayoutMode
  /** The charts after the main one, in order. */
  cells: LayoutCell[]
  /** Move the other charts' crosshair with the main chart's. */
  syncCrosshair: boolean
}

export const LAYOUTS: readonly { value: LayoutMode; label: string; charts: number }[] = [
  { value: '1', label: 'One chart', charts: 1 },
  { value: '2h', label: 'Two side by side', charts: 2 },
  { value: '2v', label: 'Two stacked', charts: 2 },
  { value: '4', label: 'Four in a grid', charts: 4 },
]

export const DEFAULT_LAYOUT: ChartLayout = {
  mode: '1',
  cells: [
    { pairId: null, interval: '4h' },
    { pairId: null, interval: '1d' },
    { pairId: null, interval: '15m' },
  ],
  syncCrosshair: true,
}

/** Display settings for the chart, kept with the other chart preferences. */
export interface ChartSettings {
  /** Axis and legend times: the viewer's zone or UTC. */
  timeZone: 'local' | 'utc'
  grid: boolean
  /** `magnet` snaps the crosshair to the close of the bar under it. */
  crosshair: 'normal' | 'magnet'
  /** Time left in the current bar, under the last price. */
  countdown: boolean
  /** Symbol and timeframe in large faint letters behind the bars. */
  watermark: boolean
  /** Dashed line and label at the last price. */
  priceLine: boolean
}

export const DEFAULT_SETTINGS: ChartSettings = {
  timeZone: 'local',
  grid: true,
  crosshair: 'normal',
  countdown: true,
  watermark: false,
  priceLine: true,
}

export const INTERVALS: readonly { value: Interval; label: string; seconds: number }[] = [
  { value: '1m', label: '1m', seconds: 60 },
  { value: '5m', label: '5m', seconds: 300 },
  { value: '15m', label: '15m', seconds: 900 },
  { value: '30m', label: '30m', seconds: 1800 },
  { value: '1h', label: '1H', seconds: 3600 },
  { value: '4h', label: '4H', seconds: 14_400 },
  { value: '1d', label: '1D', seconds: 86_400 },
  { value: '1w', label: '1W', seconds: 604_800 },
]

export const CHART_TYPES: readonly { value: ChartType; label: string }[] = [
  { value: 'candles', label: 'Candles' },
  { value: 'hollow', label: 'Hollow candles' },
  { value: 'bars', label: 'OHLC bars' },
  { value: 'heikin', label: 'Heikin Ashi' },
  { value: 'line', label: 'Line' },
  { value: 'linemarkers', label: 'Line with markers' },
  { value: 'stepline', label: 'Step line' },
  { value: 'area', label: 'Area' },
  { value: 'baseline', label: 'Baseline' },
  { value: 'columns', label: 'Columns' },
]

export const SCALE_MODES: readonly ScaleMode[] = ['normal', 'log', 'percent', 'indexed']

export function intervalSeconds(interval: Interval): number {
  return INTERVALS.find((i) => i.value === interval)?.seconds ?? 3600
}

/** Server candles use milliseconds; the chart uses seconds. */
export function toBar(c: {
  open_time: number
  open: number
  high: number
  low: number
  close: number
  volume: number
}): Bar {
  return {
    time: Math.floor(c.open_time / 1000),
    open: c.open,
    high: c.high,
    low: c.low,
    close: c.close,
    volume: c.volume,
  }
}

/**
 * Heikin Ashi bars: smoothed candles that make trends easier to see.
 * close = average of OHLC, open = midpoint of the previous HA bar.
 */
export function heikinAshi(bars: readonly Bar[]): Bar[] {
  const out: Bar[] = []
  for (const [i, b] of bars.entries()) {
    const close = (b.open + b.high + b.low + b.close) / 4
    const prev = out[i - 1]
    const open = prev ? (prev.open + prev.close) / 2 : (b.open + b.close) / 2
    out.push({
      time: b.time,
      open,
      close,
      high: Math.max(b.high, open, close),
      low: Math.min(b.low, open, close),
      volume: b.volume,
    })
  }
  return out
}
