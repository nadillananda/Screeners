import { describe, expect, it } from 'vitest'
import type { Row } from '../lib/protocol/Row'
import { RowBook } from './rowBook'

const row = (id: string, price = 1): Row => ({
  id,
  exchange: 'binance',
  base: id,
  quote: 'USDT',
  price,
  price_decimals: null,
  change_24h_pct: 0,
  quote_volume_24h: 0,
  rsi14: null,
  ema20_dist_pct: null,
  ema50_dist_pct: null,
  atr14_pct: null,
  rel_volume: null,
  stale: false,
  updated_at: 0,
})

describe('RowBook', () => {
  it('replaces everything on snapshot', () => {
    const book = new RowBook()
    book.apply({ type: 'snapshot', seq: 1, total: 2, rows: [row('a'), row('b')] })
    expect(book.ordered().map((r) => r.id)).toEqual(['a', 'b'])
  })

  it('applies upserts, removals and new order', () => {
    const book = new RowBook()
    book.apply({ type: 'snapshot', seq: 1, total: 2, rows: [row('a'), row('b')] })
    book.apply({
      type: 'delta',
      seq: 2,
      total: 2,
      order: ['c', 'b'],
      upserts: [row('c'), row('b', 5)],
      removed: ['a'],
    })
    const rows = book.ordered()
    expect(rows.map((r) => r.id)).toEqual(['c', 'b'])
    expect(rows[1]?.price).toBe(5)
  })

  it('keeps order when the delta has none', () => {
    const book = new RowBook()
    book.apply({ type: 'snapshot', seq: 1, total: 2, rows: [row('a'), row('b')] })
    book.apply({
      type: 'delta',
      seq: 2,
      total: 2,
      order: null,
      upserts: [row('a', 2)],
      removed: [],
    })
    expect(book.ordered().map((r) => r.price)).toEqual([2, 1])
  })
})
