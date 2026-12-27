import { describe, expect, it } from 'vitest'
import { type SymbolInfo, searchSymbols } from './symbolSearch'

const s = (base: string, quote: string, vol: number): SymbolInfo => ({
  id: `binance:${base}-${quote}`,
  exchange: 'binance' as const,
  base,
  quote,
  quote_volume_24h: vol,
})

describe('searchSymbols', () => {
  const all = [
    s('BNSOL', 'USDT', 9e6),
    s('RESOLV', 'USDT', 8e6),
    s('SOL', 'USDC', 2e8),
    s('SOL', 'USDT', 9e8),
    s('SOLV', 'USDT', 1e6),
  ]

  it('puts the exact symbol first, then prefixes, busiest first', () => {
    expect(searchSymbols(all, 'sol').map((x) => x.id)).toEqual([
      'binance:SOL-USDT',
      'binance:SOL-USDC',
      'binance:SOLV-USDT',
      'binance:BNSOL-USDT',
      'binance:RESOLV-USDT',
    ])
  })

  it('matches the whole pair and ignores blank queries', () => {
    expect(searchSymbols(all, 'SOLUSDC').map((x) => x.id)).toEqual(['binance:SOL-USDC'])
    expect(searchSymbols(all, '  ')).toEqual([])
  })
})
