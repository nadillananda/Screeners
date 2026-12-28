/**
 * Exchange-to-screen delay (PRD 0.4 D2). Each row update carries the time
 * of the exchange event behind it (`updated_at`, server time when the change
 * came from the server itself). The server's clock is read from its pong:
 * with the round trip split evenly, offset = server time - midpoint. The
 * pong with the shortest round trip of the last few gives the best offset.
 */

const KEEP = 500
const PONGS = 8
/** Ignore samples far outside a sane range (clock jumps, old rows). */
const MAX_MS = 10 * 60_000

export interface LatencyStats {
  p50: number
  p95: number
  samples: number
  /** Server clock minus this clock, ms. */
  offset: number
  rtt: number
}

export class Latency {
  private pongs: { rtt: number; offset: number }[] = []
  private samples: number[] = []
  private next = 0

  /** A pong came back: `sentAt` and `receivedAt` are local times, `serverNow` the server's. */
  pong(sentAt: number, receivedAt: number, serverNow: number): void {
    const rtt = receivedAt - sentAt
    if (rtt < 0) return
    this.pongs.push({ rtt, offset: serverNow - (sentAt + receivedAt) / 2 })
    if (this.pongs.length > PONGS) this.pongs.shift()
  }

  private best(): { rtt: number; offset: number } | null {
    let best: { rtt: number; offset: number } | null = null
    for (const p of this.pongs) if (!best || p.rtt < best.rtt) best = p
    return best
  }

  /** A row changed; `eventAt` is its `updated_at`. */
  observe(eventAt: number, now: number): void {
    const b = this.best()
    if (!b) return
    const d = now + b.offset - eventAt
    if (d < -1000 || d > MAX_MS) return
    if (this.samples.length < KEEP) this.samples.push(Math.max(0, d))
    else this.samples[this.next] = Math.max(0, d)
    this.next = (this.next + 1) % KEEP
  }

  stats(): LatencyStats | null {
    const b = this.best()
    if (!b || this.samples.length < 10) return null
    const sorted = [...this.samples].sort((x, y) => x - y)
    const at = (q: number) =>
      sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] ?? 0
    return { p50: at(0.5), p95: at(0.95), samples: sorted.length, offset: b.offset, rtt: b.rtt }
  }
}
