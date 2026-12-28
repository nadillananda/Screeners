#!/usr/bin/env node
// Opens many WebSocket clients with the default screen and reports what
// they receive, plus the server's CPU and memory from its metrics endpoint.
// PRD 0.4 D4; results go in docs/perf.md.
//
//   node tools/loadtest/loadtest.mjs --clients 1000 --seconds 120
//
// The server limits connections per IP (MAX_WS_PER_IP, 20 by default), so
// raise it for the run, and raise this shell's open-file limit:
//   ulimit -n 12000; MAX_WS_PER_IP=6000 docker compose up -d server
import { decode, encode } from './msgpack.mjs'

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith('--') ? [...acc, [a.slice(2), all[i + 1]]] : acc), []),
)
const URL_ = args.url ?? 'ws://localhost:8080/ws'
const METRICS = args.metrics ?? 'http://127.0.0.1:9100/metrics'
const CLIENTS = Number(args.clients ?? 100)
const SECONDS = Number(args.seconds ?? 60)
const RAMP = Number(args.ramp ?? 200) // new connections per second
/** Clients whose messages are decoded for the delay numbers. */
const SAMPLED = Number(args.sampled ?? 20)

// What a fresh browser sends: the default screen and the columns shown by
// default (web/src/features/screener fields.ts and columnMeta.ts).
const SUBSCRIBE = encode({
  type: 'subscribe',
  screen: {
    conditions: [{ field: 'quote_volume_24h', rule: { op: 'gt', value: 1_000_000 } }],
    quotes: [],
    ids: [],
    exchanges: [],
    sort: { field: 'change_24h_pct', dir: 'desc' },
    limit: 100,
    hide_stables: true,
    group_by_coin: false,
    columns: [
      'atr14_pct', 'change_1h_pct', 'change_24h_pct', 'change_7d_pct', 'ema20_dist_pct', 'ema50_dist_pct',
      'market_cap', 'price', 'quote_volume_24h', 'rel_volume', 'rsi14', 'rsi14_4h',
    ],
  },
})

const stats = { open: 0, failed: 0, closed: 0, messages: 0, bytes: 0, firstSnapshotMs: [], delays: [] }

async function scrape() {
  try {
    const text = await (await fetch(METRICS)).text()
    const get = (name) => Number(text.match(new RegExp(`^${name} (\\S+)$`, 'm'))?.[1] ?? Number.NaN)
    return {
      at: Date.now(),
      cpu: get('process_cpu_seconds_total'),
      rss: get('process_resident_memory_bytes'),
      clients: get('screeners_ws_clients'),
      sent: get('screeners_ws_bytes_sent_total'),
      sendCount: get('screeners_send_delay_seconds_count'),
      sendSum: get('screeners_send_delay_seconds_sum'),
    }
  } catch {
    return null
  }
}

function open(n) {
  const started = Date.now()
  const ws = new WebSocket(URL_)
  ws.binaryType = 'arraybuffer'
  let first = true
  /** Row id -> last update time, for sampled clients. */
  const seen = new Map()
  ws.onopen = () => {
    stats.open++
    ws.send(SUBSCRIBE)
  }
  ws.onerror = () => stats.failed++
  ws.onclose = () => stats.closed++
  ws.onmessage = (e) => {
    stats.messages++
    const len = e.data.byteLength ?? e.data.length
    stats.bytes += len
    if (first) {
      first = false
      stats.firstSnapshotMs.push(Date.now() - started)
    }
    if (n < SAMPLED && e.data instanceof ArrayBuffer) {
      const msg = decode(new Uint8Array(e.data))
      const now = Date.now()
      for (const r of msg?.rows ?? msg?.upserts ?? []) {
        const had = seen.get(r.id)
        // Only changes to rows already shown; a row that just came into
        // view carries its last update time, which can be old.
        if (msg.type === 'delta' && r.updated_at && had !== undefined && r.updated_at > had) {
          stats.delays.push(now - r.updated_at)
        }
        if (r.updated_at) seen.set(r.id, r.updated_at)
      }
      for (const id of msg?.removed ?? []) seen.delete(id)
    }
  }
  return ws
}

const pct = (list, q) => {
  if (list.length === 0) return Number.NaN
  const s = [...list].sort((a, b) => a - b)
  return s[Math.min(s.length - 1, Math.floor(q * s.length))]
}

const before = await scrape()
const sockets = []
const t0 = Date.now()
for (let i = 0; i < CLIENTS; i++) {
  sockets.push(open(i))
  if ((i + 1) % RAMP === 0) await new Promise((r) => setTimeout(r, 1000))
}
const rampMs = Date.now() - t0
console.log(`ramped ${CLIENTS} clients in ${(rampMs / 1000).toFixed(1)} s; measuring for ${SECONDS} s`)
// Count only steady state: reset after everyone has their first snapshot.
await new Promise((r) => setTimeout(r, 5000))
const base = { messages: stats.messages, bytes: stats.bytes }
stats.delays = []
const start = await scrape()
const peaks = []
for (let s = 0; s < SECONDS; s += 10) {
  await new Promise((r) => setTimeout(r, 10_000))
  const m = await scrape()
  if (m) peaks.push(m)
  process.stdout.write(`  ${s + 10}s: open ${stats.open - stats.closed}, msgs ${stats.messages - base.messages}\n`)
}
const end = await scrape()
const wall = (end?.at ?? Date.now()) - (start?.at ?? t0)
const msgs = stats.messages - base.messages
const bytes = stats.bytes - base.bytes
const result = {
  clients: CLIENTS,
  connected: stats.open - stats.closed,
  failed: stats.failed,
  seconds: Math.round(wall / 1000),
  messages_per_second: Math.round(msgs / (wall / 1000)),
  messages_per_client_per_second: +(msgs / (wall / 1000) / CLIENTS).toFixed(2),
  bytes_per_client_per_second: Math.round(bytes / (wall / 1000) / CLIENTS),
  total_mbit_per_second: +((bytes * 8) / (wall / 1000) / 1e6).toFixed(1),
  first_snapshot_ms_p50: pct(stats.firstSnapshotMs, 0.5),
  first_snapshot_ms_p95: pct(stats.firstSnapshotMs, 0.95),
  delay_ms_p50: pct(stats.delays, 0.5),
  delay_ms_p95: pct(stats.delays, 0.95),
  server_cpu_percent: start && end ? +(((end.cpu - start.cpu) / (wall / 1000)) * 100).toFixed(1) : null,
  server_rss_mb_before: before ? Math.round(before.rss / 1e6) : null,
  server_rss_mb_peak: peaks.length ? Math.round(Math.max(...peaks.map((p) => p.rss)) / 1e6) : null,
  server_send_delay_ms_mean:
    start && end && end.sendCount > start.sendCount
      ? +(((end.sendSum - start.sendSum) / (end.sendCount - start.sendCount)) * 1000).toFixed(1)
      : null,
}
console.log(JSON.stringify(result, null, 2))
for (const ws of sockets) ws.close()
setTimeout(() => process.exit(0), 1000)
