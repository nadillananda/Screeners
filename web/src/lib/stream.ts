/**
 * One shared connection for the whole app. Components subscribe to the
 * events they need; the worker does the network and decoding work.
 */
import type { FromWorker, ToWorker } from '../workers/messages'
import { streamUrl } from './api'
import type { Interval } from './protocol/Interval'
import type { Screen } from './protocol/Screen'

/** Most candle feeds the server follows for one connection. */
export const MAX_CANDLE_STREAMS = 8

type Kind = FromWorker['kind']
type EventOf<K extends Kind> = Extract<FromWorker, { kind: K }>
type Listener<K extends Kind> = (event: EventOf<K>) => void

class StreamClient {
  private worker: Worker | null = null
  private listeners = new Map<Kind, Set<(e: FromWorker) => void>>()
  private last = new Map<Kind, FromWorker>()
  private watches = new Map<string, { pairId: string; interval: Interval; count: number }>()
  private syncQueued = false

  /** Starts the worker once. Safe to call many times. */
  start(): void {
    if (this.worker) return
    this.worker = new Worker(new URL('../workers/stream.worker.ts', import.meta.url), {
      type: 'module',
    })
    this.worker.onmessage = (event: MessageEvent<FromWorker>) => this.emit(event.data)
    this.post({ kind: 'connect', url: streamUrl() })
  }

  /** Listens for one kind of event. The latest status and summary replay at once. */
  on<K extends Kind>(kind: K, fn: Listener<K>): () => void {
    const set = this.listeners.get(kind) ?? new Set()
    const wrapped = fn as (e: FromWorker) => void
    set.add(wrapped)
    this.listeners.set(kind, set)
    const cached = this.last.get(kind)
    if (cached && (kind === 'status' || kind === 'summary')) wrapped(cached)
    return () => set.delete(wrapped)
  }

  subscribe(screen: Screen): void {
    this.post({ kind: 'subscribe', screen })
  }

  /**
   * Follows live candles for a pair and timeframe until the returned
   * function is called. Several charts can watch at once; feeds are shared
   * and counted, and the first ones watched win when there are too many.
   */
  watch(pairId: string, interval: Interval): () => void {
    const key = `${pairId}|${interval}`
    const found = this.watches.get(key)
    if (found) found.count++
    else this.watches.set(key, { pairId, interval, count: 1 })
    this.queueSync()
    let released = false
    return () => {
      if (released) return
      released = true
      const w = this.watches.get(key)
      if (!w) return
      w.count--
      if (w.count <= 0) this.watches.delete(key)
      this.queueSync()
    }
  }

  /** One message per burst of watch changes, e.g. a layout opening four charts. */
  private queueSync(): void {
    if (this.syncQueued) return
    this.syncQueued = true
    queueMicrotask(() => {
      this.syncQueued = false
      const streams = [...this.watches.values()]
        .slice(0, MAX_CANDLE_STREAMS)
        .map(({ pairId, interval }) => ({ pairId, interval }))
      this.post({ kind: 'watchSet', streams })
    })
  }

  /** Follows one pair's order book and large trades; `null` stops. */
  watchDepth(
    pairId: string | null,
    opts: { book: boolean; trades: boolean; minQuote: number },
  ): void {
    this.post({ kind: 'watchDepth', pairId, ...opts })
  }

  /** New socket with the current cookies, after signing in or out. */
  reconnect(): void {
    if (this.worker) this.post({ kind: 'reconnect' })
  }

  private post(msg: ToWorker): void {
    this.start()
    this.worker?.postMessage(msg)
  }

  private emit(event: FromWorker): void {
    this.last.set(event.kind, event)
    for (const fn of this.listeners.get(event.kind) ?? []) fn(event)
  }
}

export const stream = new StreamClient()
