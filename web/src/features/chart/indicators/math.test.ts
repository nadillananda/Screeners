import { describe, expect, it } from 'vitest'
import { type Bar, heikinAshi } from '../types'
import {
  atr,
  bollinger,
  cci,
  ema,
  macd,
  obv,
  psar,
  rsi,
  type Series,
  sma,
  stochastic,
  vwap,
  wma,
} from './math'

// Same closes as the Rust indicator tests, extended to 40 bars.
const CLOSES = [
  44.34, 44.09, 44.15, 43.61, 44.33, 44.83, 45.1, 45.42, 45.84, 46.08, 45.89, 46.03, 45.61, 46.28,
  46.28, 46.0, 46.03, 46.41, 46.22, 45.64, 46.21, 46.25, 45.71, 46.45, 45.78, 45.35, 44.03, 44.18,
  44.22, 44.57, 43.42, 42.66, 43.13, 43.5, 44.1, 44.85, 45.2, 44.95, 45.6, 46.05,
]

// Hourly bars from 2026-01-01 00:00 UTC, so VWAP resets at index 24.
const BARS: Bar[] = CLOSES.map((c, i) => {
  const o = i > 0 ? (CLOSES[i - 1] as number) : c
  return {
    time: 1_767_225_600 + i * 3600,
    open: o,
    high: Math.max(o, c) + 0.3,
    low: Math.min(o, c) - 0.25,
    close: c,
    volume: 100 + i * 7,
  }
})

const last = (s: Series) => s[s.length - 1] as number

function close(actual: number | null | undefined, expected: number) {
  expect(actual).not.toBeNull()
  expect(actual as number).toBeCloseTo(expected, 3)
}

describe('matches screeners-core', () => {
  it('RSI uses Wilder smoothing (same reference as the Rust test)', () => {
    const out = rsi(CLOSES.slice(0, 20), 14).filter((v) => v != null)
    const expected = [70.4641, 66.2496, 66.4809, 69.3469, 66.2947, 57.915]
    expect(out).toHaveLength(expected.length)
    out.forEach((v, i) => {
      close(v, expected[i] as number)
    })
  })

  it('EMA is seeded with the SMA', () => {
    const out = ema(CLOSES.slice(0, 20), 10).filter((v) => v != null)
    close(out[0], 44.779)
    close(out[10], 45.8704)
  })
})

describe('indicators', () => {
  it('SMA and WMA', () => {
    expect(sma([1, 2, 3, 6], 3)).toEqual([null, null, 2, 11 / 3])
    close(last(wma(CLOSES, 5)), 45.5167)
  })

  it('Bollinger Bands use population standard deviation', () => {
    const bb = bollinger(CLOSES, 20, 2)
    close(last(bb.mid), 44.8105)
    close(last(bb.upper), 47.0064)
    close(last(bb.lower), 42.6146)
  })

  it('MACD line, signal and histogram', () => {
    const m = macd(CLOSES, 12, 26, 9)
    close(last(m.line), 0.0106)
    close(last(m.signal), -0.1715)
    close(last(m.hist), 0.1822)
    expect(m.signal.findIndex((v) => v != null)).toBe(33)
  })

  it('Stochastic, ATR, CCI and OBV', () => {
    const st = stochastic(BARS, 14, 3, 3)
    close(last(st.k), 79.2774)
    close(last(st.d), 69.6218)
    close(last(atr(BARS, 14)), 1.0278)
    close(last(cci(BARS, 20)), 79.3582)
    expect(last(obv(BARS))).toBe(2540)
  })

  it('VWAP resets at the start of each UTC day', () => {
    const v = vwap(BARS, 'day')
    close(v[23], 45.7054)
    close(v[24], 46.02)
    close(last(v), 44.5066)
  })

  it('Parabolic SAR', () => {
    const p = psar(BARS, 0.02, 0.2)
    close(p[5], 43.36)
    close(last(p), 42.8946)
  })

  it('Heikin Ashi', () => {
    const ha = heikinAshi(BARS.slice(0, 2))
    close(ha[0]?.open, 44.34)
    close(ha[0]?.close, 44.3525)
    close(ha[1]?.open, 44.3462)
    close(ha[1]?.close, 44.2275)
  })

  it('handles empty input', () => {
    expect(rsi([], 14)).toEqual([])
    expect(psar([], 0.02, 0.2)).toEqual([])
  })
})
