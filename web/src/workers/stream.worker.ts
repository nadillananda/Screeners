/**
 * Owns the WebSocket so decoding and merging never block the UI thread.
 * Posts the ordered rows to the main thread at most every FLUSH_MS.
 */
import { decode, encode } from '@msgpack/msgpack'
import type { ClientMessage } from '../lib/protocol/ClientMessage'
import type { Screen } from '../lib/protocol/Screen'
import type { ServerMessage } from '../lib/protocol/ServerMessage'
import type { FromWorker, ToWorker } from './messages'
import { RowBook } from './rowBook'

const FLUSH_MS = 250
const PING_MS = 25_000
const BACKOFF_BASE_MS = 500
const BACKOFF_MAX_MS = 30_000

// The DOM `Worker` type has the right shape for the worker's own scope.
const scope = self as unknown as Worker

let url: string | null = null
let socket: WebSocket | null = null
let screen: Screen | null = null
let attempt = 0
let dirty = false
const book = new RowBook()

function post(msg: FromWorker): void {
  scope.postMessage(msg)
}

function send(msg: ClientMessage): void {
  if (socket?.readyState === WebSocket.OPEN) socket.send(encode(msg))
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
    if (screen) send({ type: 'subscribe', screen })
  }

  ws.onmessage = (event: MessageEvent<ArrayBuffer | string>) => {
    if (typeof event.data === 'string') return
    const msg = decode(new Uint8Array(event.data)) as ServerMessage
    if (msg.type === 'error') post({ kind: 'error', message: msg.message })
    else if (book.apply(msg)) dirty = true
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
  }
})

setInterval(() => {
  if (!dirty) return
  dirty = false
  post({ kind: 'rows', seq: book.seq, total: book.total, rows: book.ordered() })
}, FLUSH_MS)

setInterval(() => send({ type: 'ping' }), PING_MS)
