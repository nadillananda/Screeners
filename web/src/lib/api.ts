import type { Candle } from './protocol/Candle'
import type { Interval } from './protocol/Interval'
import type { Screen } from './protocol/Screen'

export interface Preset {
  slug: string
  name: string
  screen: Screen
}

export interface SavedScreen {
  slug: string
  name: string
  screen: Screen
  created_at: string
}

async function getJson<T>(path: string, signal?: AbortSignal): Promise<T> {
  const res = await fetch(path, { signal, headers: { accept: 'application/json' } })
  if (!res.ok) throw new Error(await errorMessage(res))
  return (await res.json()) as T
}

async function errorMessage(res: Response): Promise<string> {
  try {
    const body = (await res.json()) as { error?: { message?: string } }
    return body.error?.message ?? `request failed (${res.status})`
  } catch {
    return `request failed (${res.status})`
  }
}

export function fetchPresets(signal?: AbortSignal): Promise<Preset[]> {
  return getJson<Preset[]>('/api/v1/presets', signal)
}

export function fetchCandles(
  pair: string,
  interval: Interval,
  opts: { limit?: number; end?: number; signal?: AbortSignal } = {},
): Promise<{ candles: Candle[] }> {
  const q = new URLSearchParams({ pair, interval, limit: String(opts.limit ?? 500) })
  if (opts.end != null) q.set('end', String(opts.end))
  return getJson(`/api/v1/candles?${q}`, opts.signal)
}

export async function saveScreen(name: string, screen: Screen): Promise<SavedScreen> {
  const res = await fetch('/api/v1/screens', {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json' },
    body: JSON.stringify({ name, screen }),
  })
  if (!res.ok) throw new Error(await errorMessage(res))
  return (await res.json()) as SavedScreen
}

export function fetchScreen(slug: string, signal?: AbortSignal): Promise<SavedScreen> {
  return getJson<SavedScreen>(`/api/v1/screens/${encodeURIComponent(slug)}`, signal)
}

/** WebSocket URL on the same origin as the page. */
export function streamUrl(): string {
  const scheme = window.location.protocol === 'https:' ? 'wss' : 'ws'
  return `${scheme}://${window.location.host}/ws`
}
