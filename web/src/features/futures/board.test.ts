import { describe, expect, it } from 'vitest'
import type { FuturesBoard } from '../../lib/protocol/FuturesBoard'
import { coinLines, linePath, per8h, untilText } from './board'

const board: FuturesBoard = {
  stats: [
    {
      venue: 'hyperliquid',
      base: 'BTC',
      funding: { rate: 0.00001, interval_hours: 1, next_at: null },
      open_interest_usd: 10,
      mark: 1,
      relayed: false,
    },
    {
      venue: 'binance',
      base: 'BTC',
      funding: { rate: 0.0001, interval_hours: 8, next_at: null },
      open_interest_usd: null,
      mark: null,
      relayed: true,
    },
    {
      venue: 'hyperliquid',
      base: 'ETH',
      funding: null,
      open_interest_usd: 5,
      mark: 1,
      relayed: false,
    },
  ],
  coins: [
    {
      base: 'BTC',
      funding_8h_pct: 0.009,
      open_interest_usd: 10,
      oi_change_1h_pct: null,
      oi_change_4h_pct: null,
      oi_change_24h_pct: null,
    },
    {
      base: 'ETH',
      funding_8h_pct: null,
      open_interest_usd: 5,
      oi_change_1h_pct: null,
      oi_change_4h_pct: null,
      oi_change_24h_pct: null,
    },
  ],
  long_short: [{ venue: 'okx', base: 'ETH', long_pct: 60, at: 0 }],
  liquidations: [],
  liquidation_totals: [],
  sources: [],
  updated_at: 0,
}

describe('futures board', () => {
  it('lines up each coin across exchanges', () => {
    const lines = coinLines(board)
    expect(lines.map((l) => l.coin.base)).toEqual(['BTC', 'ETH'])
    expect(lines[0]?.byVenue.binance?.relayed).toBe(true)
    expect(lines[1]?.longShort.okx?.long_pct).toBe(60)
    expect(coinLines(board, 'et').map((l) => l.coin.base)).toEqual(['ETH'])
  })

  it('compares funding as an 8h rate', () => {
    expect(per8h(board.stats[0])).toBeCloseTo(0.008)
    expect(per8h(board.stats[1])).toBeCloseTo(0.01)
    expect(per8h(board.stats[2])).toBeNull()
  })

  it('draws a line through the points', () => {
    expect(
      linePath(
        [
          [0, 1],
          [10, 3],
          [20, 2],
        ],
        100,
        50,
      ),
    ).toBe('M0.0,50.0 L50.0,0.0 L100.0,25.0')
    expect(linePath([[0, 1]], 100, 50)).toBe('')
  })

  it('says how long until the next payment', () => {
    expect(untilText(30_000)).toBe('now')
    expect(untilText(14 * 60_000)).toBe('in 14m')
    expect(untilText(125 * 60_000)).toBe('in 2h 05m')
  })
})
