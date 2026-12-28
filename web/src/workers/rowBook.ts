import type { Row } from '../lib/protocol/Row'
import type { RowPatch } from '../lib/protocol/RowPatch'
import type { ServerMessage } from '../lib/protocol/ServerMessage'

/** A row with every value empty, for the fields a patch leaves out. */
const EMPTY: Omit<Row, 'id'> = {
  exchange: 'binance',
  base: '',
  quote: '',
  price: 0,
  price_decimals: null,
  change_24h_pct: 0,
  quote_volume_24h: 0,
  rsi14: null,
  ema20_dist_pct: null,
  ema50_dist_pct: null,
  atr14_pct: null,
  rel_volume: null,
  change_1h_pct: null,
  change_4h_pct: null,
  change_7d_pct: null,
  change_30d_pct: null,
  rsi14_15m: null,
  rsi14_4h: null,
  rsi14_1d: null,
  ema50_1d_dist_pct: null,
  ema200_1d_dist_pct: null,
  buy_share_1h: null,
  buy_share_24h: null,
  market_cap: null,
  market_cap_rank: null,
  markets: null,
  price_gap_pct: null,
  funding_8h_pct: null,
  open_interest_usd: null,
  oi_change_24h_pct: null,
  stale: false,
  updated_at: 0,
}

/**
 * Lays a patch over the row it updates, or over an empty row for a new one.
 * A field missing from the patch keeps its value; `null` clears it.
 */
export function applyPatch(prev: Row | undefined, patch: RowPatch): Row {
  return { ...(prev ?? { ...EMPTY, id: patch.id }), ...patch } as Row
}

/**
 * The worker's copy of the current screen result. Applies snapshots and
 * deltas from the server and hands out rows in display order.
 */
export class RowBook {
  private rows = new Map<string, Row>()
  private order: string[] = []
  seq = 0
  total = 0

  /** Returns true when the visible result changed. */
  apply(msg: ServerMessage): boolean {
    switch (msg.type) {
      case 'snapshot':
        this.rows = new Map(msg.rows.map((p) => [p.id, applyPatch(undefined, p)]))
        this.order = msg.rows.map((p) => p.id)
        this.seq = msg.seq
        this.total = msg.total
        return true
      case 'delta':
        for (const id of msg.removed) this.rows.delete(id)
        for (const patch of msg.upserts) {
          this.rows.set(patch.id, applyPatch(this.rows.get(patch.id), patch))
        }
        this.order = msg.order ?? this.order.filter((id) => this.rows.has(id))
        this.seq = msg.seq
        this.total = msg.total
        return true
      default:
        return false
    }
  }

  /** The row's last update time, if the client holds it. */
  updatedAt(id: string): number | undefined {
    return this.rows.get(id)?.updated_at
  }

  ordered(): Row[] {
    const out: Row[] = []
    for (const id of this.order) {
      const row = this.rows.get(id)
      if (row) out.push(row)
    }
    return out
  }

  clear(): void {
    this.rows.clear()
    this.order = []
    this.total = 0
  }
}
