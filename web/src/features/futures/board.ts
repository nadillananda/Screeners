import type { CoinFutures } from '../../lib/protocol/CoinFutures'
import type { FuturesBoard } from '../../lib/protocol/FuturesBoard'
import type { LongShort } from '../../lib/protocol/LongShort'
import type { PerpStat } from '../../lib/protocol/PerpStat'
import type { PerpVenue } from '../../lib/protocol/PerpVenue'

export const VENUES: PerpVenue[] = ['binance', 'bybit', 'okx', 'hyperliquid']
export const VENUE_NAME: Record<PerpVenue, string> = {
  binance: 'Binance',
  bybit: 'Bybit',
  okx: 'OKX',
  hyperliquid: 'Hyperliquid',
}

/** One coin with each exchange's numbers side by side. */
export interface CoinLine {
  coin: CoinFutures
  byVenue: Partial<Record<PerpVenue, PerpStat>>
  longShort: Partial<Record<PerpVenue, LongShort>>
}

/** Funding as an 8h rate in percent, so hourly and 8-hourly rates compare. */
export function per8h(stat: PerpStat | undefined): number | null {
  const f = stat?.funding
  if (!f || f.interval_hours <= 0) return null
  return ((f.rate * 8) / f.interval_hours) * 100
}

/** Coins by open interest, largest first, matching `search` if given. */
export function coinLines(board: FuturesBoard, search = ''): CoinLine[] {
  const q = search.trim().toUpperCase()
  const stats = new Map<string, Partial<Record<PerpVenue, PerpStat>>>()
  for (const s of board.stats) {
    const m = stats.get(s.base) ?? {}
    m[s.venue] = s
    stats.set(s.base, m)
  }
  const ls = new Map<string, Partial<Record<PerpVenue, LongShort>>>()
  for (const l of board.long_short) {
    const m = ls.get(l.base) ?? {}
    m[l.venue] = l
    ls.set(l.base, m)
  }
  return board.coins
    .filter((c) => !q || c.base.includes(q))
    .map((coin) => ({
      coin,
      byVenue: stats.get(coin.base) ?? {},
      longShort: ls.get(coin.base) ?? {},
    }))
}

/** An SVG path for `[time, value]` points scaled into `w` by `h`. */
export function linePath(points: [number, number][], w: number, h: number): string {
  if (points.length < 2) return ''
  const xs = points.map((p) => p[0])
  const ys = points.map((p) => p[1])
  const [x0, x1] = [Math.min(...xs), Math.max(...xs)]
  const [y0, y1] = [Math.min(...ys), Math.max(...ys)]
  const x = (v: number) => (x1 > x0 ? ((v - x0) / (x1 - x0)) * w : 0)
  const y = (v: number) => (y1 > y0 ? h - ((v - y0) / (y1 - y0)) * h : h / 2)
  return points
    .map(([t, v], i) => `${i ? 'L' : 'M'}${x(t).toFixed(1)},${y(v).toFixed(1)}`)
    .join(' ')
}

/** Time until a moment: `in 2h 05m`, `in 14m`, or `now`. */
export function untilText(ms: number): string {
  if (ms <= 60_000) return 'now'
  const m = Math.round(ms / 60_000)
  return m >= 60 ? `in ${Math.floor(m / 60)}h ${String(m % 60).padStart(2, '0')}m` : `in ${m}m`
}
