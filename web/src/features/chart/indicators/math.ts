/**
 * Indicator math. Every function returns an array aligned with its input,
 * with `null` where there is not enough data yet.
 *
 * SMA, EMA, RSI and ATR use the same definitions as `screeners-core`, and the
 * tests reuse the same reference values, so the chart and the screener agree.
 */
import type { Bar } from '../types'

export type Series = (number | null)[]

export function sma(values: readonly (number | null)[], period: number): Series {
  const out: Series = []
  let sum = 0
  let count = 0
  for (let i = 0; i < values.length; i++) {
    const v = values[i]
    const old = i >= period ? values[i - period] : null
    if (v != null) {
      sum += v
      count++
    }
    if (old != null) {
      sum -= old
      count--
    }
    out.push(count === period ? sum / period : null)
  }
  return out
}

/** Seeded with the SMA of the first `period` values, smoothing 2 / (n + 1). */
export function ema(values: readonly (number | null)[], period: number): Series {
  const out: Series = []
  const k = 2 / (period + 1)
  let prev: number | null = null
  let seedSum = 0
  let seen = 0
  for (const v of values) {
    if (v == null) {
      out.push(prev)
      continue
    }
    if (prev == null) {
      seedSum += v
      seen++
      if (seen === period) prev = seedSum / period
      out.push(prev)
    } else {
      prev = prev + (v - prev) * k
      out.push(prev)
    }
  }
  return out
}

/** Weighted moving average: the newest value gets weight n, the oldest 1. */
export function wma(values: readonly number[], period: number): Series {
  const denom = (period * (period + 1)) / 2
  return values.map((_, i) => {
    if (i < period - 1) return null
    let acc = 0
    for (let j = 0; j < period; j++) acc += (values[i - j] ?? 0) * (period - j)
    return acc / denom
  })
}

/** Wilder's RSI: simple mean of the first `period` changes, then smoothing. */
export function rsi(closes: readonly number[], period: number): Series {
  const out: Series = [null]
  let avgGain = 0
  let avgLoss = 0
  for (let i = 1; i < closes.length; i++) {
    const change = (closes[i] ?? 0) - (closes[i - 1] ?? 0)
    const gain = Math.max(change, 0)
    const loss = Math.max(-change, 0)
    if (i <= period) {
      avgGain += gain
      avgLoss += loss
      if (i === period) {
        avgGain /= period
        avgLoss /= period
      }
    } else {
      avgGain = (avgGain * (period - 1) + gain) / period
      avgLoss = (avgLoss * (period - 1) + loss) / period
    }
    out.push(i >= period ? toRsi(avgGain, avgLoss) : null)
  }
  return closes.length === 0 ? [] : out
}

function toRsi(gain: number, loss: number): number {
  if (gain === 0 && loss === 0) return 50
  if (loss === 0) return 100
  return 100 - 100 / (1 + gain / loss)
}

/** Bollinger Bands: SMA plus and minus `mult` population standard deviations. */
export function bollinger(closes: readonly number[], period: number, mult: number) {
  const mid = sma(closes, period)
  const upper: Series = []
  const lower: Series = []
  for (let i = 0; i < closes.length; i++) {
    const m = mid[i]
    if (m == null) {
      upper.push(null)
      lower.push(null)
      continue
    }
    let sq = 0
    for (let j = i - period + 1; j <= i; j++) sq += ((closes[j] ?? 0) - m) ** 2
    const sd = Math.sqrt(sq / period)
    upper.push(m + mult * sd)
    lower.push(m - mult * sd)
  }
  return { mid, upper, lower }
}

/** MACD line, its signal line and the histogram between them. */
export function macd(closes: readonly number[], fast: number, slow: number, signal: number) {
  const f = ema(closes, fast)
  const s = ema(closes, slow)
  const line: Series = closes.map((_, i) => {
    const a = f[i]
    const b = s[i]
    return a != null && b != null ? a - b : null
  })
  const sig = ema(line, signal)
  const hist: Series = line.map((v, i) => {
    const g = sig[i]
    return v != null && g != null ? v - g : null
  })
  return { line, signal: sig, hist }
}

/** Stochastic oscillator: %K smoothed by `smooth`, %D = SMA of %K. */
export function stochastic(bars: readonly Bar[], period: number, smooth: number, d: number) {
  const raw: Series = bars.map((b, i) => {
    if (i < period - 1) return null
    let hh = -Infinity
    let ll = Infinity
    for (let j = i - period + 1; j <= i; j++) {
      hh = Math.max(hh, bars[j]?.high ?? hh)
      ll = Math.min(ll, bars[j]?.low ?? ll)
    }
    return hh === ll ? 50 : (100 * (b.close - ll)) / (hh - ll)
  })
  const k = sma(raw, smooth)
  return { k, d: sma(k, d) }
}

/** Wilder's ATR. The first bar's true range is its high minus low. */
export function atr(bars: readonly Bar[], period: number): Series {
  const out: Series = []
  let value = 0
  for (const [i, b] of bars.entries()) {
    const prev = bars[i - 1]
    const tr = prev
      ? Math.max(b.high - b.low, Math.abs(b.high - prev.close), Math.abs(b.low - prev.close))
      : b.high - b.low
    if (i < period) {
      value += tr
      if (i === period - 1) value /= period
    } else {
      value = (value * (period - 1) + tr) / period
    }
    out.push(i >= period - 1 ? value : null)
  }
  return out
}

/** On-balance volume, starting at zero. */
export function obv(bars: readonly Bar[]): Series {
  let total = 0
  return bars.map((b, i) => {
    const prev = bars[i - 1]
    if (prev) {
      if (b.close > prev.close) total += b.volume
      else if (b.close < prev.close) total -= b.volume
    }
    return total
  })
}

/** Commodity Channel Index with the usual 0.015 constant. */
export function cci(bars: readonly Bar[], period: number): Series {
  const tp = bars.map((b) => (b.high + b.low + b.close) / 3)
  const mean = sma(tp, period)
  return tp.map((v, i) => {
    const m = mean[i]
    if (m == null) return null
    let dev = 0
    for (let j = i - period + 1; j <= i; j++) dev += Math.abs((tp[j] ?? 0) - m)
    dev /= period
    return dev === 0 ? 0 : (v - m) / (0.015 * dev)
  })
}

export type VwapAnchor = 'day' | 'week' | 'month'

/** Volume-weighted average price of the typical price, reset each period (UTC). */
export function vwap(bars: readonly Bar[], anchor: VwapAnchor): Series {
  let key = ''
  let pv = 0
  let vol = 0
  return bars.map((b) => {
    const k = anchorKey(b.time, anchor)
    if (k !== key) {
      key = k
      pv = 0
      vol = 0
    }
    pv += ((b.high + b.low + b.close) / 3) * b.volume
    vol += b.volume
    return vol > 0 ? pv / vol : null
  })
}

function anchorKey(time: number, anchor: VwapAnchor): string {
  const d = new Date(time * 1000)
  if (anchor === 'month') return `${d.getUTCFullYear()}-${d.getUTCMonth()}`
  if (anchor === 'week') return String(Math.floor((time / 86_400 + 3) / 7)) // weeks start Monday
  return `${d.getUTCFullYear()}-${d.getUTCMonth()}-${d.getUTCDate()}`
}

/** Wilder's Parabolic SAR. Returns the stop level for each bar. */
export function psar(bars: readonly Bar[], step: number, max: number): Series {
  const first = bars[0]
  const second = bars[1]
  if (!first || !second) return bars.map(() => null)
  let long = second.close >= first.close
  let sar = long ? first.low : first.high
  let ep = long ? first.high : first.low
  let af = step
  const out: Series = [null]
  for (let i = 1; i < bars.length; i++) {
    const b = bars[i] as Bar
    const p1 = bars[i - 1] as Bar
    const p2 = bars[i - 2] ?? p1
    sar = sar + af * (ep - sar)
    if (long) {
      sar = Math.min(sar, p1.low, p2.low)
      if (b.low < sar) {
        long = false
        sar = ep
        ep = b.low
        af = step
      } else if (b.high > ep) {
        ep = b.high
        af = Math.min(af + step, max)
      }
    } else {
      sar = Math.max(sar, p1.high, p2.high)
      if (b.high > sar) {
        long = true
        sar = ep
        ep = b.high
        af = step
      } else if (b.low < ep) {
        ep = b.low
        af = Math.min(af + step, max)
      }
    }
    out.push(sar)
  }
  return out
}
