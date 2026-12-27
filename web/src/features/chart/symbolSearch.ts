import type { Exchange } from '../../lib/protocol/Exchange'

/** One entry of `GET /api/v1/symbols`. */
export interface SymbolInfo {
  id: string
  exchange: Exchange
  base: string
  quote: string
  /** 24h volume in the quote asset, for ranking ties. */
  quote_volume_24h?: number
}

/**
 * Coins matching `query`: exact symbol matches first, then symbols that
 * start with it, then the rest, busiest first within each group. `query`
 * may also be the whole pair, like "SOLUSDT".
 */
export function searchSymbols(all: SymbolInfo[], query: string, limit = 30): SymbolInfo[] {
  const q = query.trim().toUpperCase()
  if (!q) return []
  const rank = (s: SymbolInfo) => (s.base === q ? 0 : s.base.startsWith(q) ? 1 : 2)
  return all
    .filter((s) => s.base.includes(q) || `${s.base}${s.quote}`.includes(q))
    .sort(
      (a, b) =>
        rank(a) - rank(b) ||
        (b.quote_volume_24h ?? 0) - (a.quote_volume_24h ?? 0) ||
        a.id.localeCompare(b.id),
    )
    .slice(0, limit)
}
