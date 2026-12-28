import { describe, expect, it } from 'vitest'
import { squarify } from './treemap'

describe('squarify', () => {
  it('fills the area with tiles sized by value', () => {
    const items = [6, 6, 4, 3, 2, 2, 1].map((value, i) => ({ id: `c${i}`, value }))
    const tiles = squarify(items, 6, 4)
    expect(tiles).toHaveLength(7)
    const area = tiles.reduce((s, t) => s + t.w * t.h, 0)
    expect(area).toBeCloseTo(24)
    // Each tile's area matches its share of the total.
    for (const t of tiles) {
      const value = items.find((i) => i.id === t.id)?.value ?? 0
      expect(t.w * t.h).toBeCloseTo((value / 24) * 24)
    }
    // Everything stays inside, and nothing is long and thin.
    for (const t of tiles) {
      expect(t.x).toBeGreaterThanOrEqual(-1e-9)
      expect(t.y).toBeGreaterThanOrEqual(-1e-9)
      expect(t.x + t.w).toBeLessThanOrEqual(6 + 1e-9)
      expect(t.y + t.h).toBeLessThanOrEqual(4 + 1e-9)
      expect(Math.max(t.w / t.h, t.h / t.w)).toBeLessThan(4)
    }
  })

  it('puts the biggest first and skips empty values', () => {
    const tiles = squarify(
      [
        { id: 'small', value: 1 },
        { id: 'none', value: 0 },
        { id: 'big', value: 9 },
      ],
      10,
      10,
    )
    expect(tiles.map((t) => t.id)).toEqual(['big', 'small'])
    expect(squarify([], 10, 10)).toEqual([])
  })
})
