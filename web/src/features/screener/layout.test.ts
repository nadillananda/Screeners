import { describe, expect, it } from 'vitest'
import {
  EMPTY_LAYOUT,
  gridTracks,
  isDefaultLayout,
  MAX_WIDTH,
  MIN_WIDTH,
  minTableWidth,
  moveColumn,
  normalizeLayout,
  orderedIds,
  resizeColumn,
  toggleHidden,
  withAddedHidden,
} from './layout'

const ALL = ['watch', 'symbol', 'price', 'change', 'volume', 'rsi']

describe('column layout', () => {
  it('keeps pinned columns first and adds new columns at the end', () => {
    const layout = { ...EMPTY_LAYOUT, order: ['rsi', 'price'] }
    expect(orderedIds(ALL, layout)).toEqual(['watch', 'symbol', 'rsi', 'price', 'change', 'volume'])
  })

  it('moves a column and ignores pinned ones', () => {
    const moved = moveColumn(EMPTY_LAYOUT, ALL, 'rsi', 0)
    expect(orderedIds(ALL, moved)).toEqual(['watch', 'symbol', 'rsi', 'price', 'change', 'volume'])
    expect(moveColumn(moved, ALL, 'symbol', 3)).toBe(moved)
    const clamped = moveColumn(moved, ALL, 'rsi', 99)
    expect(orderedIds(ALL, clamped).at(-1)).toBe('rsi')
  })

  it('clamps widths and can reset one', () => {
    let layout = resizeColumn(EMPTY_LAYOUT, 'price', 10)
    expect(layout.widths.price).toBe(MIN_WIDTH)
    layout = resizeColumn(layout, 'price', 10_000)
    expect(layout.widths.price).toBe(MAX_WIDTH)
    layout = resizeColumn(layout, 'price', null)
    expect(layout.widths).toEqual({})
  })

  it('never hides pinned columns', () => {
    expect(toggleHidden(EMPTY_LAYOUT, 'symbol')).toBe(EMPTY_LAYOUT)
    expect(toggleHidden(EMPTY_LAYOUT, 'rsi').hidden).toEqual(['rsi'])
    expect(toggleHidden({ ...EMPTY_LAYOUT, hidden: ['rsi'] }, 'rsi').hidden).toEqual([])
  })

  it('cleans up whatever comes back from storage or a link', () => {
    expect(normalizeLayout(null, ALL)).toEqual(EMPTY_LAYOUT)
    expect(normalizeLayout('junk', ALL)).toEqual(EMPTY_LAYOUT)
    expect(
      normalizeLayout(
        {
          order: ['rsi', 'rsi', 'nope', 'symbol', 3],
          widths: { price: 9999, nope: 100, rsi: Number.NaN, change: 120.4 },
          hidden: ['watch', 'volume'],
        },
        ALL,
      ),
    ).toEqual({ order: ['rsi'], widths: { price: MAX_WIDTH, change: 120 }, hidden: ['volume'] })
  })

  it('sums column minimums so the table scrolls instead of squeezing', () => {
    const layout = resizeColumn(EMPTY_LAYOUT, 'price', 150)
    expect(
      minTableWidth(['watch', 'price', 'rsi'], layout, { watch: '36px' }, 'minmax(100px, 1fr)'),
    ).toBe(36 + 150 + 100)
  })

  it('builds grid tracks from widths and defaults', () => {
    const layout = resizeColumn(EMPTY_LAYOUT, 'price', 150)
    expect(gridTracks(['watch', 'price', 'rsi'], layout, { watch: '36px' }, '1fr')).toBe(
      '36px 150px 1fr',
    )
  })
})

describe('column ids', () => {
  it('start with the pinned columns and match the layout code', async () => {
    const { ALL_COLUMN_IDS, OPTIONAL_COLUMNS } = await import('./columnMeta')
    expect(ALL_COLUMN_IDS.slice(0, 2)).toEqual(['watch', 'symbol'])
    expect(OPTIONAL_COLUMNS).not.toContain('symbol')
    expect(OPTIONAL_COLUMNS).toEqual(ALL_COLUMN_IDS.slice(2))
  })
})

describe('columns added hidden', () => {
  const added = [{ v: 2, ids: ['rsi'] }]

  it('hides them once in layouts saved before they existed', () => {
    const old = withAddedHidden({ ...EMPTY_LAYOUT, hidden: ['volume'] }, added, 2)
    expect(old.hidden).toEqual(['volume', 'rsi'])
    expect(old.v).toBe(2)
  })

  it('leaves a current layout alone, so a column turned on stays on', () => {
    const current = { ...EMPTY_LAYOUT, hidden: [], v: 2 }
    expect(withAddedHidden(current, added, 2)).toBe(current)
  })

  it('compares with the defaults to tell a custom layout', () => {
    const defaults = withAddedHidden(EMPTY_LAYOUT, added, 2)
    expect(isDefaultLayout(defaults, defaults)).toBe(true)
    expect(isDefaultLayout({ ...defaults, hidden: [] }, defaults)).toBe(false)
  })
})
