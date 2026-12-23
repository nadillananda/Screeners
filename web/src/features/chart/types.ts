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

export type ChartType = 'candles' | 'hollow' | 'bars' | 'line' | 'area' | 'heikin'
export type ScaleMode = 'normal' | 'log' | 'percent'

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
  { value: 'line', label: 'Line' },
  { value: 'area', label: 'Area' },
  { value: 'heikin', label: 'Heikin Ashi' },
]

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
