/**
 * More indicator math, built from each indicator's published definition.
 * Same conventions as `math.ts`: output arrays line up with the input, with
 * `null` where there is not enough data yet. Wilder smoothing is seeded with
 * a simple average, like `atr` and `rsi`.
 */
import type { Bar } from '../types'
import { atr, ema, rsi, type Series, sma, type VwapAnchor, wma } from './math'

/** WMA that skips windows containing a gap. */
function wmaGaps(values: readonly (number | null)[], period: number): Series {
  const denom = (period * (period + 1)) / 2
  return values.map((_, i) => {
    if (i < period - 1) return null
    let acc = 0
    for (let j = 0; j < period; j++) {
      const v = values[i - j]
      if (v == null) return null
      acc += v * (period - j)
    }
    return acc / denom
  })
}

/** Wilder smoothing (RMA) of a series that may start with gaps. */
function rma(values: readonly (number | null)[], period: number): Series {
  const out: Series = []
  let value: number | null = null
  let seed = 0
  let seen = 0
  for (const v of values) {
    if (v == null) {
      out.push(value)
      continue
    }
    if (value == null) {
      seed += v
      seen++
      if (seen === period) value = seed / period
    } else {
      value = (value * (period - 1) + v) / period
    }
    out.push(value)
  }
  return out
}

/** Highest of `get(bar)` over the window ending at each bar. */
function rolling(bars: readonly Bar[], period: number, pick: (b: Bar) => number, max: boolean) {
  return bars.map((_, i) => {
    if (i < period - 1) return null
    let best = max ? -Infinity : Infinity
    for (let j = i - period + 1; j <= i; j++) {
      const v = pick(bars[j] as Bar)
      best = max ? Math.max(best, v) : Math.min(best, v)
    }
    return best
  })
}

/** Hull moving average: WMA(2 × WMA(n/2) − WMA(n), √n). Turns fast with little lag. */
export function hma(closes: readonly number[], period: number): Series {
  const half = wma(closes, Math.max(1, Math.floor(period / 2)))
  const full = wma(closes, period)
  const diff = closes.map((_, i) => {
    const h = half[i]
    const f = full[i]
    return h != null && f != null ? 2 * h - f : null
  })
  return wmaGaps(diff, Math.max(1, Math.round(Math.sqrt(period))))
}

/** Volume-weighted moving average of the close. */
export function vwma(bars: readonly Bar[], period: number): Series {
  return bars.map((_, i) => {
    if (i < period - 1) return null
    let pv = 0
    let vol = 0
    for (let j = i - period + 1; j <= i; j++) {
      const b = bars[j] as Bar
      pv += b.close * b.volume
      vol += b.volume
    }
    return vol > 0 ? pv / vol : null
  })
}

/**
 * SuperTrend: an ATR band below price in an uptrend and above it in a
 * downtrend. The trend flips when the close crosses the active band.
 */
export function supertrend(bars: readonly Bar[], period: number, mult: number) {
  const range = atr(bars, period)
  const line: Series = []
  const up: boolean[] = []
  let upper = 0
  let lower = 0
  let trendUp = true
  let started = false
  for (const [i, b] of bars.entries()) {
    const a = range[i]
    if (a == null) {
      line.push(null)
      up.push(true)
      continue
    }
    const mid = (b.high + b.low) / 2
    const basicUpper = mid + mult * a
    const basicLower = mid - mult * a
    const prevClose = bars[i - 1]?.close ?? b.close
    if (!started) {
      upper = basicUpper
      lower = basicLower
      trendUp = b.close >= mid
      started = true
    } else {
      upper = basicUpper < upper || prevClose > upper ? basicUpper : upper
      lower = basicLower > lower || prevClose < lower ? basicLower : lower
      if (trendUp && b.close < lower) trendUp = false
      else if (!trendUp && b.close > upper) trendUp = true
    }
    line.push(trendUp ? lower : upper)
    up.push(trendUp)
  }
  return { line, up }
}

/** Keltner Channels: an EMA with bands a multiple of ATR away. */
export function keltner(bars: readonly Bar[], period: number, mult: number, atrPeriod: number) {
  const mid = ema(
    bars.map((b) => b.close),
    period,
  )
  const range = atr(bars, atrPeriod)
  const band = (sign: number) =>
    mid.map((m, i) => {
      const a = range[i]
      return m != null && a != null ? m + sign * mult * a : null
    })
  return { upper: band(1), mid, lower: band(-1) }
}

/** Donchian Channels: highest high and lowest low over the window. */
export function donchian(bars: readonly Bar[], period: number) {
  const upper = rolling(bars, period, (b) => b.high, true)
  const lower = rolling(bars, period, (b) => b.low, false)
  const mid = upper.map((u, i) => {
    const l = lower[i]
    return u != null && l != null ? (u + l) / 2 : null
  })
  return { upper, mid, lower }
}

/** Wilder's Directional Movement: +DI, −DI and ADX. */
export function dmi(bars: readonly Bar[], period: number, adxPeriod: number) {
  const tr: Series = [null]
  const plusDm: Series = [null]
  const minusDm: Series = [null]
  for (let i = 1; i < bars.length; i++) {
    const b = bars[i] as Bar
    const p = bars[i - 1] as Bar
    const up = b.high - p.high
    const down = p.low - b.low
    plusDm.push(up > down && up > 0 ? up : 0)
    minusDm.push(down > up && down > 0 ? down : 0)
    tr.push(Math.max(b.high - b.low, Math.abs(b.high - p.close), Math.abs(b.low - p.close)))
  }
  const sTr = rma(tr, period)
  const sPlus = rma(plusDm, period)
  const sMinus = rma(minusDm, period)
  const plus: Series = sTr.map((t, i) => {
    const s = sPlus[i]
    return t != null && s != null ? (t === 0 ? 0 : (100 * s) / t) : null
  })
  const minus: Series = sTr.map((t, i) => {
    const s = sMinus[i]
    return t != null && s != null ? (t === 0 ? 0 : (100 * s) / t) : null
  })
  const dx: Series = plus.map((p, i) => {
    const m = minus[i]
    if (p == null || m == null) return null
    return p + m === 0 ? 0 : (100 * Math.abs(p - m)) / (p + m)
  })
  return { plus, minus, adx: rma(dx, adxPeriod) }
}

/** Stochastic of RSI: where RSI sits in its own recent range, 0 to 100. */
export function stochRsi(
  closes: readonly number[],
  rsiPeriod: number,
  period: number,
  smoothK: number,
  smoothD: number,
) {
  const r = rsi(closes, rsiPeriod)
  const raw: Series = r.map((v, i) => {
    if (v == null || i < period - 1) return null
    let hi = -Infinity
    let lo = Infinity
    for (let j = i - period + 1; j <= i; j++) {
      const x = r[j]
      if (x == null) return null
      hi = Math.max(hi, x)
      lo = Math.min(lo, x)
    }
    return hi === lo ? 50 : (100 * (v - lo)) / (hi - lo)
  })
  const k = sma(raw, smoothK)
  return { k, d: sma(k, smoothD) }
}

/** Money Flow Index: a volume-weighted RSI of the typical price. */
export function mfi(bars: readonly Bar[], period: number): Series {
  const tp = bars.map((b) => (b.high + b.low + b.close) / 3)
  return bars.map((_, i) => {
    if (i < period) return null
    let pos = 0
    let neg = 0
    for (let j = i - period + 1; j <= i; j++) {
      const flow = (tp[j] as number) * (bars[j] as Bar).volume
      if ((tp[j] as number) > (tp[j - 1] as number)) pos += flow
      else if ((tp[j] as number) < (tp[j - 1] as number)) neg += flow
    }
    if (neg === 0) return pos === 0 ? 50 : 100
    return 100 - 100 / (1 + pos / neg)
  })
}

/** Williams %R: where the close sits below the recent high, 0 to −100. */
export function williamsR(bars: readonly Bar[], period: number): Series {
  const hh = rolling(bars, period, (b) => b.high, true)
  const ll = rolling(bars, period, (b) => b.low, false)
  return bars.map((b, i) => {
    const h = hh[i]
    const l = ll[i]
    if (h == null || l == null) return null
    return h === l ? -50 : (-100 * (h - b.close)) / (h - l)
  })
}

/** Rate of change: percent change from `period` bars ago. */
export function roc(closes: readonly number[], period: number): Series {
  return closes.map((c, i) => {
    const old = closes[i - period]
    return old == null || old === 0 ? null : ((c - old) / old) * 100
  })
}

/** Aroon: how recently the window's high (up) and low (down) were made, 0 to 100. */
export function aroon(bars: readonly Bar[], period: number) {
  const up: Series = []
  const down: Series = []
  for (let i = 0; i < bars.length; i++) {
    if (i < period) {
      up.push(null)
      down.push(null)
      continue
    }
    let hi = -Infinity
    let lo = Infinity
    let hiAt = i
    let loAt = i
    // The window holds period + 1 bars, so a high made right now gives 100.
    for (let j = i - period; j <= i; j++) {
      const b = bars[j] as Bar
      if (b.high >= hi) {
        hi = b.high
        hiAt = j
      }
      if (b.low <= lo) {
        lo = b.low
        loAt = j
      }
    }
    up.push((100 * (period - (i - hiAt))) / period)
    down.push((100 * (period - (i - loAt))) / period)
  }
  return { up, down }
}

/** Chaikin Money Flow: share of volume that closed in the upper part of the bar, −1 to 1. */
export function cmf(bars: readonly Bar[], period: number): Series {
  const mfv = bars.map((b) => {
    const span = b.high - b.low
    return span === 0 ? 0 : ((b.close - b.low - (b.high - b.close)) / span) * b.volume
  })
  return bars.map((_, i) => {
    if (i < period - 1) return null
    let flow = 0
    let vol = 0
    for (let j = i - period + 1; j <= i; j++) {
      flow += mfv[j] as number
      vol += (bars[j] as Bar).volume
    }
    return vol === 0 ? 0 : flow / vol
  })
}

/** Floor-trader pivot points from the previous day, week or month (UTC). */
export function pivots(bars: readonly Bar[], anchor: VwapAnchor) {
  const names = ['p', 'r1', 's1', 'r2', 's2', 'r3', 's3'] as const
  const out = Object.fromEntries(names.map((n) => [n, [] as Series])) as Record<
    (typeof names)[number],
    Series
  >
  let key = ''
  let cur: { high: number; low: number; close: number } | null = null
  let levels: Record<(typeof names)[number], number> | null = null
  for (const b of bars) {
    const k = periodKey(b.time, anchor)
    if (k !== key) {
      // A new period: its levels come from the one that just ended.
      if (cur && key !== '') {
        const { high: h, low: l, close: c } = cur
        const p = (h + l + c) / 3
        levels = {
          p,
          r1: 2 * p - l,
          s1: 2 * p - h,
          r2: p + (h - l),
          s2: p - (h - l),
          r3: h + 2 * (p - l),
          s3: l - 2 * (h - p),
        }
      }
      key = k
      cur = { high: b.high, low: b.low, close: b.close }
    } else if (cur) {
      cur.high = Math.max(cur.high, b.high)
      cur.low = Math.min(cur.low, b.low)
      cur.close = b.close
    }
    for (const n of names) out[n].push(levels ? levels[n] : null)
  }
  return out
}

function periodKey(time: number, anchor: VwapAnchor): string {
  const d = new Date(time * 1000)
  if (anchor === 'month') return `${d.getUTCFullYear()}-${d.getUTCMonth()}`
  if (anchor === 'week') return String(Math.floor((time / 86_400 + 3) / 7))
  return `${d.getUTCFullYear()}-${d.getUTCMonth()}-${d.getUTCDate()}`
}

/** One price row of a volume profile. */
export interface ProfileRow {
  low: number
  high: number
  up: number
  down: number
}

/**
 * Volume by price over `bars`: each bar's volume is spread evenly across
 * the rows its high-low range covers, split by whether it closed up or
 * down. Returns the rows (low to high), the busiest row (point of control)
 * and the rows holding `valueShare` of the volume around it (value area).
 */
export function volumeProfile(bars: readonly Bar[], rows: number, valueShare = 0.7) {
  let lo = Infinity
  let hi = -Infinity
  for (const b of bars) {
    lo = Math.min(lo, b.low)
    hi = Math.max(hi, b.high)
  }
  if (!Number.isFinite(lo) || hi <= lo) return null
  const step = (hi - lo) / rows
  const out: ProfileRow[] = Array.from({ length: rows }, (_, i) => ({
    low: lo + i * step,
    high: lo + (i + 1) * step,
    up: 0,
    down: 0,
  }))
  for (const b of bars) {
    const first = Math.min(rows - 1, Math.floor((b.low - lo) / step))
    const last = Math.min(rows - 1, Math.floor((b.high - lo) / step))
    const share = b.volume / (last - first + 1)
    for (let r = first; r <= last; r++) {
      const row = out[r] as ProfileRow
      if (b.close >= b.open) row.up += share
      else row.down += share
    }
  }
  const total = out.reduce((s, r) => s + r.up + r.down, 0)
  let poc = 0
  out.forEach((r, i) => {
    const best = out[poc] as ProfileRow
    if (r.up + r.down > best.up + best.down) poc = i
  })
  // Grow the value area from the point of control toward the busier side.
  let from = poc
  let to = poc
  let inside = (out[poc] as ProfileRow).up + (out[poc] as ProfileRow).down
  while (inside < total * valueShare && (from > 0 || to < rows - 1)) {
    const below = from > 0 ? (out[from - 1] as ProfileRow) : null
    const above = to < rows - 1 ? (out[to + 1] as ProfileRow) : null
    const vb = below ? below.up + below.down : -1
    const va = above ? above.up + above.down : -1
    if (va >= vb) {
      to++
      inside += va
    } else {
      from--
      inside += vb
    }
  }
  return { rows: out, poc, valueArea: [from, to] as const, total }
}
