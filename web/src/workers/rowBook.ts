import type { Row } from '../lib/protocol/Row'
import type { ServerMessage } from '../lib/protocol/ServerMessage'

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
        this.rows = new Map(msg.rows.map((r) => [r.id, r]))
        this.order = msg.rows.map((r) => r.id)
        this.seq = msg.seq
        this.total = msg.total
        return true
      case 'delta':
        for (const id of msg.removed) this.rows.delete(id)
        for (const row of msg.upserts) this.rows.set(row.id, row)
        this.order = msg.order ?? this.order.filter((id) => this.rows.has(id))
        this.seq = msg.seq
        this.total = msg.total
        return true
      default:
        return false
    }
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
