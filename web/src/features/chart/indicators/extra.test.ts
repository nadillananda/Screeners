import { describe, expect, it } from 'vitest'
import type { Bar } from '../types'
import {
  aroon,
  cmf,
  dmi,
  donchian,
  hma,
  keltner,
  mfi,
  pivots,
  roc,
  stochRsi,
  supertrend,
  volumeProfile,
  vwma,
  williamsR,
} from './extra'
import { wma } from './math'

const bar = (time: number, open: number, high: number, low: number, close: number, volume = 1) => ({
  time,
  open,
  high,
  low,
  close,
  volume,
})

/** A steady climb: each bar 1 higher than the last. */
const rising: Bar[] = Array.from({ length: 60 }, (_, i) =>
  bar(i * 3600, 100 + i, 101 + i, 99 + i, 100.5 + i),
)
const falling: Bar[] = rising.map((b, i) => ({
  ...b,
  open: 200 - i,
  high: 201 - i,
  low: 199 - i,
  close: 199.5 - i,
}))
const last = <T>(xs: readonly T[]) => xs[xs.length - 1]

describe('moving averages', () => {
  it('HMA is WMA(2 × WMA(n/2) − WMA(n), √n)', () => {
    const closes = rising.map((b) => b.close)
    const half = wma(closes, 8)
    const full = wma(closes, 16)
    const diff = closes.map((_, i) => 2 * (half[i] ?? 0) - (full[i] ?? 0))
    const expected = wma(diff, 4)
    const got = hma(closes, 16)
    expect(got[17]).toBeNull()
    expect(got[30]).toBeCloseTo(expected[30] as number, 9)
    // On a straight line it lags by 2/3 of a bar, far less than WMA(16) (5 bars).
    expect((closes[30] as number) - (got[30] as number)).toBeCloseTo(2 / 3, 9)
  })

  it('VWMA weighs closes by volume', () => {
    const bars = [bar(0, 1, 1, 1, 10, 1), bar(1, 1, 1, 1, 20, 3)]
    expect(vwma(bars, 2)).toEqual([null, 17.5])
  })
})

describe('trend tools', () => {
  it('SuperTrend stays under price in an uptrend and over it in a downtrend', () => {
    const up = supertrend(rising, 10, 3)
    expect(last(up.up)).toBe(true)
    expect(last(up.line) as number).toBeLessThan(last(rising)?.low as number)
    const down = supertrend(falling, 10, 3)
    expect(last(down.up)).toBe(false)
    expect(last(down.line) as number).toBeGreaterThan(last(falling)?.high as number)
  })

  it('ADX rises in a steady trend, with +DI over −DI when climbing', () => {
    const d = dmi(rising, 14, 14)
    expect(d.adx[26]).toBeNull()
    // Every bar moves up by 1 with a true range of 2: +DI 50, −DI 0, ADX 100.
    expect(last(d.plus) as number).toBeCloseTo(50, 9)
    expect(last(d.minus)).toBe(0)
    expect(last(d.adx) as number).toBeCloseTo(100, 9)
    expect(last(dmi(falling, 14, 14).minus) as number).toBeCloseTo(50, 9)
  })

  it('Aroon is 100 when the high was made on this bar', () => {
    const a = aroon(rising, 14)
    expect(a.up[13]).toBeNull()
    expect(last(a.up)).toBe(100)
    expect(last(a.down)).toBe(0)
  })

  it('pivots come from the previous day', () => {
    const day = 86_400
    const bars = [
      bar(0, 10, 12, 8, 11),
      bar(3600, 11, 13, 9, 10),
      bar(day, 10, 10, 10, 10),
      bar(day + 3600, 10, 10, 10, 10),
    ]
    const p = pivots(bars, 'day')
    // Day one: high 13, low 8, close 10. P = 31 / 3.
    expect(p.p[1]).toBeNull()
    expect(p.p[2]).toBeCloseTo(31 / 3)
    expect(p.r1[2]).toBeCloseTo((2 * 31) / 3 - 8)
    expect(p.s1[3]).toBeCloseTo((2 * 31) / 3 - 13)
    expect(p.r2[2]).toBeCloseTo(31 / 3 + 5)
  })
})

describe('channels', () => {
  it('Donchian tracks the window high and low', () => {
    const d = donchian(rising, 20)
    expect(d.upper[18]).toBeNull()
    expect(d.upper[19]).toBe(120)
    expect(d.lower[19]).toBe(99)
    expect(d.mid[19]).toBe(109.5)
  })

  it('Keltner bands sit an ATR multiple from the EMA', () => {
    const k = keltner(rising, 20, 2, 10)
    const i = 40
    const width = (k.upper[i] as number) - (k.mid[i] as number)
    expect(width).toBeCloseTo((k.mid[i] as number) - (k.lower[i] as number), 9)
    // True range is 2 on every bar after the first, so the band is 4 wide.
    expect(width).toBeCloseTo(4, 6)
  })
})

describe('oscillators', () => {
  it('Williams %R is 0 at the high and −100 at the low', () => {
    expect(last(williamsR(rising, 14)) as number).toBeCloseTo(-100 * (0.5 / 15), 9)
    const atLow = [...rising.slice(0, 20), bar(99, 100, 110, 50, 50)]
    expect(last(williamsR(atLow, 14))).toBe(-100)
  })

  it('ROC is the percent change from N bars ago', () => {
    const r = roc([100, 110, 121], 1)
    expect(r[0]).toBeNull()
    expect(r[1]).toBeCloseTo(10, 9)
    expect(r[2]).toBeCloseTo(10, 9)
    expect(roc([100, 0, 50], 1)[2]).toBeNull()
  })

  it('MFI is 100 when money only flowed in', () => {
    expect(last(mfi(rising, 14))).toBe(100)
    expect(last(mfi(falling, 14))).toBe(0)
  })

  it('Stochastic RSI stays within 0 to 100', () => {
    const wobble = rising.map((b, i) => ({ ...b, close: b.close + (i % 3) * 2 }))
    const s = stochRsi(
      wobble.map((b) => b.close),
      14,
      14,
      3,
      3,
    )
    const values = s.k.filter((v): v is number => v != null)
    expect(values.length).toBeGreaterThan(10)
    expect(values.every((v) => v >= 0 && v <= 100)).toBe(true)
  })

  it('CMF is 1 when every bar closes at its high', () => {
    const atHigh = rising.map((b) => ({ ...b, close: b.high }))
    expect(last(cmf(atHigh, 20))).toBe(1)
    // Closes sit three quarters up each bar: multiplier (1.5 − 0.5) / 2.
    expect(last(cmf(rising, 20)) as number).toBeCloseTo(0.5, 9)
  })
})

describe('volume profile', () => {
  it('spreads volume by price and finds the busiest row', () => {
    const bars = [bar(0, 1, 2, 1, 2, 10), bar(1, 2, 2, 1, 1, 30), bar(2, 4, 4, 3, 4, 5)]
    const vp = volumeProfile(bars, 3)
    expect(vp).not.toBeNull()
    if (!vp) return
    // Rows of width 1 from 1 to 4. The first two bars cover the bottom row
    // (and the top of their range touches the second row).
    expect(vp.total).toBeCloseTo(45)
    expect(vp.poc).toBe(0)
    expect(vp.rows[0]?.up).toBeCloseTo(5)
    expect(vp.rows[0]?.down).toBeCloseTo(15)
    expect(vp.valueArea[0]).toBe(0)
    expect(volumeProfile([bar(0, 1, 1, 1, 1)], 10)).toBeNull()
  })
})
