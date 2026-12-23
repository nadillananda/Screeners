import type { Screen } from './protocol/Screen'

export interface Preset {
  slug: string
  name: string
  screen: Screen
}

async function getJson<T>(path: string, signal?: AbortSignal): Promise<T> {
  const res = await fetch(path, { signal, headers: { accept: 'application/json' } })
  if (!res.ok) throw new Error(`${path} returned ${res.status}`)
  return (await res.json()) as T
}

export function fetchPresets(signal?: AbortSignal): Promise<Preset[]> {
  return getJson<Preset[]>('/api/v1/presets', signal)
}

/** WebSocket URL on the same origin as the page. */
export function streamUrl(): string {
  const scheme = window.location.protocol === 'https:' ? 'wss' : 'ws'
  return `${scheme}://${window.location.host}/ws`
}
