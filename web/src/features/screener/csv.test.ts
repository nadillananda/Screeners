import { describe, expect, it } from 'vitest'
import { applyPatch } from '../../workers/rowBook'
import { toCsv } from './csv'

describe('toCsv', () => {
  it('writes plain numbers under the column labels', () => {
    const row = applyPatch(undefined, {
      id: 'binance:BTC-USDT',
      exchange: 'binance',
      base: 'BTC',
      quote: 'USDT',
      price: 49237.1,
      rsi14: 46.67,
    })
    const csv = toCsv([row], ['watch', 'symbol', 'price', 'rsi14', 'atr14_pct'])
    expect(csv.split('\r\n')).toEqual([
      'Exchange,Pair,Price,RSI 1h,ATR 14 %',
      'Binance,BTC/USDT,49237.1,46.67,',
    ])
  })

  it('quotes cells that need it', () => {
    const row = applyPatch(undefined, { id: 'x', exchange: 'binance', base: 'A,B', quote: 'USD' })
    expect(toCsv([row], []).split('\r\n')[1]).toBe('Binance,"A,B/USD"')
  })
})
