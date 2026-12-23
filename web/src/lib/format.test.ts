import { describe, expect, it } from 'vitest'
import { direction, formatPct, formatPrice, formatVolume } from './format'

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
