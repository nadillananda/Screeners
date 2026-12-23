/**
 * One shared connection for the whole app. Components subscribe to the
 * events they need; the worker does the network and decoding work.
 */
import type { FromWorker, ToWorker } from '../workers/messages'
import { streamUrl } from './api'
import type { Interval } from './protocol/Interval'
import type { Screen } from './protocol/Screen'

type Kind = FromWorker['kind']
type EventOf<K extends Kind> = Extract<FromWorker, { kind: K }>
type Listener<K extends Kind> = (event: EventOf<K>) => void

class StreamClient {
  private worker: Worker | null = null
  private listeners = new Map<Kind, Set<(e: FromWorker) => void>>()
  private last = new Map<Kind, FromWorker>()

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

  watchCandles(pairId: string, interval: Interval): void {
    this.post({ kind: 'watchCandles', pairId, interval })
  }

  unwatchCandles(): void {
    this.post({ kind: 'unwatchCandles' })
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
