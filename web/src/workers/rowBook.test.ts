import { describe, expect, it } from 'vitest'
import type { Row } from '../lib/protocol/Row'
import { applyPatch, RowBook } from './rowBook'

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

  it('lays a patch over the row it changes', () => {
    const book = new RowBook()
    book.apply({ type: 'snapshot', seq: 1, total: 1, rows: [{ ...row('a'), rsi14: 40 }] })
    book.apply({
      type: 'delta',
      seq: 2,
      total: 1,
      order: null,
      upserts: [{ id: 'a', price: 2, updated_at: 5 }],
      removed: [],
    })
    const a = book.ordered()[0]
    expect([a?.price, a?.rsi14, a?.base, a?.updated_at]).toEqual([2, 40, 'a', 5])
  })
})

describe('applyPatch', () => {
  it('clears a value sent as null and keeps missing ones', () => {
    const next = applyPatch({ ...row('a'), rsi14: 40, atr14_pct: 2 }, { id: 'a', rsi14: null })
    expect([next.rsi14, next.atr14_pct]).toEqual([null, 2])
  })

  it('fills fields a new row leaves out', () => {
    const fresh = applyPatch(undefined, { id: 'x', price: 3 })
    expect([fresh.id, fresh.price, fresh.rsi14, fresh.stale]).toEqual(['x', 3, null, false])
  })
})
