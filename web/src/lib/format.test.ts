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
