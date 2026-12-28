/**
 * Owns the WebSocket so decoding and merging never block the UI thread.
 * Table rows go to the main thread at most every FLUSH_MS; chart candles,
 * the chart's row and the summary are forwarded as they arrive.
 */
import { decode, encode } from '@msgpack/msgpack'
import type { ClientMessage } from '../lib/protocol/ClientMessage'
import type { Interval } from '../lib/protocol/Interval'
import type { Screen } from '../lib/protocol/Screen'
import type { ServerMessage } from '../lib/protocol/ServerMessage'
import { Latency } from './latency'
import type { FromWorker, ToWorker } from './messages'
import { RowBook } from './rowBook'

const FLUSH_MS = 250
const PING_MS = 25_000
const LATENCY_MS = 5_000
const latency = new Latency()
/** When the ping awaiting a pong went out; 0 when none is. */
let pingAt = 0
const BACKOFF_BASE_MS = 500
const BACKOFF_MAX_MS = 30_000

// The DOM `Worker` type has the right shape for the worker's own scope.
const scope = self as unknown as Worker

let url: string | null = null
let socket: WebSocket | null = null
let screen: Screen | null = null
let watches: { pairId: string; interval: Interval }[] = []
let depth: ClientMessage | null = null
let attempt = 0
let openedBefore = false
let dirty = false
const book = new RowBook()

function post(msg: FromWorker): void {
  scope.postMessage(msg)
}

function send(msg: ClientMessage): void {
  if (socket?.readyState === WebSocket.OPEN) socket.send(encode(msg, { ignoreUndefined: true }))
}

function sendWatches(): void {
  send({
    type: 'watch_candles_set',
    streams: watches.map((w) => ({ pair_id: w.pairId, interval: w.interval })),
  })
}

function handle(msg: ServerMessage): void {
  switch (msg.type) {
    case 'snapshot':
    case 'delta':
      if (msg.type === 'delta') {
        const now = Date.now()
        // Only changes to rows already shown: a row that just moved into
        // view carries its last update time, which can be minutes old.
        for (const r of msg.upserts) {
          const had = book.updatedAt(r.id)
          if (r.updated_at && had !== undefined && r.updated_at > had)
            latency.observe(r.updated_at, now)
        }
      }
      if (book.apply(msg)) dirty = true
      break
    case 'error':
      post({ kind: 'error', message: msg.message })
      break
    case 'summary':
      post({ kind: 'summary', summary: msg.summary })
      break
    case 'pair_row':
      post({ kind: 'pairRow', row: msg.row })
      break
    case 'candle':
      post({
        kind: 'candle',
        pairId: msg.pair_id,
        interval: msg.interval,
        candle: msg.candle,
        closed: msg.closed,
      })
      break
    case 'resync_candles':
      post({ kind: 'resync', pairId: msg.pair_id, interval: msg.interval })
      break
    case 'alert':
      post({ kind: 'alert', alert: msg.alert })
      break
    case 'book':
      post({ kind: 'book', pairId: msg.pair_id, book: msg.book })
      break
    case 'trades':
      post({ kind: 'trades', pairId: msg.pair_id, trades: msg.trades })
      break
    case 'pong':
      if (pingAt) latency.pong(pingAt, Date.now(), msg.now)
      pingAt = 0
      break
  }
}

function connect(): void {
  if (!url) return
  post({ kind: 'status', status: 'connecting' })
  const ws = new WebSocket(url)
  ws.binaryType = 'arraybuffer'
  socket = ws

  ws.onopen = () => {
    attempt = 0
    post({ kind: 'status', status: 'live' })
    // A few quick pings give a clock offset soon after connecting.
    for (const ms of [0, 1500, 4000]) setTimeout(ping, ms)
    if (screen) send({ type: 'subscribe', screen })
    if (watches.length > 0) sendWatches()
    if (depth) send(depth)
    // Candles may have been missed while we were away.
    if (openedBefore) for (const w of watches) post({ kind: 'resync', ...w })
    openedBefore = true
  }

  ws.onmessage = (event: MessageEvent<ArrayBuffer | string>) => {
    if (typeof event.data === 'string') return
    handle(decode(new Uint8Array(event.data)) as ServerMessage)
  }

  ws.onclose = () => {
    if (socket !== ws) return
    socket = null
    post({ kind: 'status', status: 'offline' })
    const ceiling = Math.min(BACKOFF_MAX_MS, BACKOFF_BASE_MS * 2 ** attempt)
    attempt += 1
    setTimeout(connect, ceiling / 2 + Math.random() * (ceiling / 2))
  }
}

scope.addEventListener('message', (event: MessageEvent<ToWorker>) => {
  const msg = event.data
  switch (msg.kind) {
    case 'connect':
      if (url !== msg.url) {
        url = msg.url
        socket?.close()
        connect()
      }
      break
    case 'subscribe':
      screen = msg.screen
      book.clear()
      dirty = true
      send({ type: 'subscribe', screen })
      break
    case 'watchSet':
      watches = msg.streams
      sendWatches()
      break
    case 'watchDepth':
      depth = {
        type: 'watch_depth',
        pair_id: msg.pairId,
        book: msg.book,
        trades: msg.trades,
        min_quote: msg.minQuote,
      }
      send(depth)
      if (!msg.pairId) depth = null
      break
    case 'reconnect': {
      // Detach first so the old socket's close does not schedule a retry.
      const old = socket
      socket = null
      old?.close()
      attempt = 0
      connect()
      break
    }
  }
})

setInterval(() => {
  if (!dirty) return
  dirty = false
  post({ kind: 'rows', seq: book.seq, total: book.total, rows: book.ordered() })
}, FLUSH_MS)

function ping(): void {
  pingAt = Date.now()
  send({ type: 'ping' })
}

setInterval(ping, PING_MS)

setInterval(() => {
  const stats = latency.stats()
  if (stats) post({ kind: 'latency', stats })
}, LATENCY_MS)
