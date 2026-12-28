import { describe, expect, it } from 'vitest'
import {
  direction,
  formatPct,
  formatPrice,
  formatVolume,
  pairLabel,
  splitPair,
  timeAgo,
} from './format'

describe('format', () => {
  it('formats prices by size', () => {
    expect(formatPrice(97312.456)).toBe('97,312.46')
    expect(formatPrice(0.000123456)).toBe('0.0001235')
    // Five significant digits from 1, so stablecoins do not all read 1.00.
    expect(formatPrice(1.0001)).toBe('1.0001')
    expect(formatPrice(59.73)).toBe('59.730')
    expect(formatPrice(183.9)).toBe('183.90')
  })

  it("uses the pair's own decimals when known", () => {
    expect(formatPrice(1.0001, 4)).toBe('1.0001')
    expect(formatPrice(1.04, 3)).toBe('1.040')
    expect(formatPrice(59.73, 2)).toBe('59.73')
    expect(formatPrice(49237.1, 2)).toBe('49,237.10')
    expect(formatPrice(12, 0)).toBe('12')
    expect(formatPrice(1.5, null)).toBe('1.5000')
    // Out of range falls back to the size rule.
    expect(formatPrice(1.5, 99)).toBe('1.5000')
  })

  it('signs percentages and handles missing values', () => {
    expect(formatPct(3.256)).toBe('+3.26%')
    expect(formatPct(-1)).toBe('-1.00%')
    expect(formatPct(null)).toBe('—')
  })

  it('compacts volume', () => {
    expect(formatVolume(1_850_000_000)).toBe('1.85B')
  })

  it('reports direction', () => {
    expect(direction(2)).toBe(1)
    expect(direction(-0.1)).toBe(-1)
    expect(direction(null)).toBe(0)
  })
})

describe('pairs and times', () => {
  it('splits pair ids', () => {
    expect(splitPair('binance:BTC-USDT')).toEqual({
      exchange: 'binance',
      base: 'BTC',
      quote: 'USDT',
    })
    expect(pairLabel('okx:ETH-USDC')).toBe('ETH/USDC')
  })

  it('says how long ago something happened', () => {
    const now = Date.parse('2026-12-23T12:00:00Z')
    expect(timeAgo('2026-12-23T11:59:50Z', now)).toBe('just now')
    expect(timeAgo('2026-12-23T11:55:00Z', now)).toBe('5 minutes ago')
    expect(timeAgo('2026-12-23T09:00:00Z', now)).toBe('3 hours ago')
    expect(timeAgo('2026-12-22T12:00:00Z', now)).toBe('yesterday')
    expect(timeAgo('2026-11-01T12:00:00Z', now)).toBe('Nov 1, 2026')
    expect(timeAgo('not a date', now)).toBe('')
  })
})
