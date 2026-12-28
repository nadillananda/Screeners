import { describe, expect, it } from 'vitest'
import { describeCondition, isField, makeRule, parseAmount } from './fields'

describe('fields', () => {
  it('builds rules from form input', () => {
    expect(makeRule('lt', '30')).toEqual({ op: 'lt', value: 30 })
    expect(makeRule('between', '9', '3')).toEqual({ op: 'between', min: 3, max: 9 })
    expect(makeRule('gt', 'abc')).toBeNull()
    expect(makeRule('between', '1', '')).toBeNull()
    expect(makeRule('gt', '1M')).toEqual({ op: 'gt', value: 1_000_000 })
    expect(makeRule('gt', '1.5b')).toEqual({ op: 'gt', value: 1_500_000_000 })
  })

  it('reads amounts with K, M, B and T', () => {
    expect(parseAmount('30')).toBe(30)
    expect(parseAmount('-2.5')).toBe(-2.5)
    expect(parseAmount(' 2B ')).toBe(2e9)
    expect(parseAmount('1e9')).toBe(1e9)
    expect(parseAmount('.5k')).toBe(500)
    expect(parseAmount('1M5')).toBeNaN()
    expect(parseAmount('abc')).toBeNaN()
  })

  it('describes conditions in plain words', () => {
    expect(describeCondition({ field: 'rsi14', rule: { op: 'lt', value: 30 } })).toBe('RSI 1h < 30')
    expect(describeCondition({ field: 'rsi14_4h', rule: { op: 'gt', value: 70 } })).toBe(
      'RSI 4h > 70',
    )
    expect(
      describeCondition({ field: 'change_24h_pct', rule: { op: 'between', min: 1, max: 5 } }),
    ).toBe('Change 24h % 1 to 5')
    expect(
      describeCondition({ field: 'quote_volume_24h', rule: { op: 'gt', value: 1_000_000 } }),
    ).toBe('Volume 24h > 1M')
  })

  it('knows which column ids are sortable fields', () => {
    expect(isField('rsi14')).toBe(true)
    expect(isField('symbol')).toBe(false)
  })
})
