import type { CreationOptionsJSON, RequestOptionsJSON } from './passkeys'
import type { Candle } from './protocol/Candle'
import type { CoinInfo } from './protocol/CoinInfo'
import type { FuturesBoard } from './protocol/FuturesBoard'
import type { Interval } from './protocol/Interval'
import type { Row } from './protocol/Row'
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
  /** Column layout saved with the screen, if any. Checked before use. */
  layout: unknown
  created_at: string
}

export interface PasskeyInfo {
  id: string
  name: string
  created_at: string
  last_used_at: string | null
}

export interface Me {
  id: string
  display_name: string
  created_at: string
  passkeys: PasskeyInfo[]
  /** Verified address for email sign-in, if any. */
  email: string | null
}

/** A sign-in link's token, or an address with the code from the email. */
export type EmailProof = { token: string } | { email: string; code: string }

export interface AlertInfo {
  id: string
  screen_slug: string
  screen_name: string
  on_enter: boolean
  on_leave: boolean
  active: boolean
  /** Also sent with Web Push to the user's devices. */
  push: boolean
  webhook_url: string | null
  webhook_secret: string | null
  webhook_paused: boolean
  webhook_error: string | null
  /** Pauses itself after the first check that finds something. */
  once: boolean
  /** Switches off at this time (RFC 3339). */
  ends_at: string | null
  /** Why the server paused it. */
  paused_reason: 'fired' | 'ended' | null
  created_at: string
}

/** A browser with push turned on. */
export interface PushDevice {
  id: string
  label: string | null
  /** Turned on from this browser. */
  current: boolean
  created_at: string
  last_ok_at: string | null
}

export interface AlertEventInfo {
  id: number | string
  alert_id: string
  screen_name: string
  pair_id: string
  kind: 'enter' | 'leave'
  price: number
  created_at: string
}

/** An HTTP error with the server's message and status. */
export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
  ) {
    super(message)
  }
}

async function request<T>(
  method: string,
  path: string,
  body?: unknown,
  signal?: AbortSignal,
): Promise<T> {
  const headers: Record<string, string> = { accept: 'application/json' }
  if (body !== undefined) headers['content-type'] = 'application/json'
  const res = await fetch(path, {
    method,
    signal,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  if (!res.ok) throw new ApiError(await errorMessage(res), res.status)
  // 202 and 204 replies carry no body.
  const text = await res.text()
  return (text ? JSON.parse(text) : undefined) as T
}

async function errorMessage(res: Response): Promise<string> {
  try {
    const body = (await res.json()) as { error?: { message?: string } }
    return body.error?.message ?? `request failed (${res.status})`
  } catch {
    return `request failed (${res.status})`
  }
}

const enc = encodeURIComponent

export function fetchPresets(signal?: AbortSignal): Promise<Preset[]> {
  return request('GET', '/api/v1/presets', undefined, signal)
}

export function fetchCandles(
  pair: string,
  interval: Interval,
  opts: { limit?: number; end?: number; signal?: AbortSignal } = {},
): Promise<{ candles: Candle[] }> {
  const q = new URLSearchParams({ pair, interval, limit: String(opts.limit ?? 500) })
  if (opts.end != null) q.set('end', String(opts.end))
  return request('GET', `/api/v1/candles?${q}`, undefined, opts.signal)
}

export function saveScreen(name: string, screen: Screen, layout?: unknown): Promise<SavedScreen> {
  return request('POST', '/api/v1/screens', { name, screen, layout })
}

export interface CoinDetails {
  coin: CoinInfo | null
  markets: Row[]
}

/** What CoinGecko says about a coin, and every tracked pair of it. */
export function fetchCoin(base: string, signal?: AbortSignal): Promise<CoinDetails> {
  return request('GET', `/api/v1/coins/${enc(base)}`, undefined, signal)
}

/** Funding, open interest, long/short and liquidations across futures exchanges. */
export function fetchFutures(signal?: AbortSignal): Promise<FuturesBoard> {
  return request('GET', '/api/v1/futures', undefined, signal)
}

export interface OpenInterestHistory {
  base: string
  /** `[Unix milliseconds, US dollars]`, oldest first. */
  points: [number, number][]
}

export function fetchOpenInterest(
  base: string,
  days: number,
  signal?: AbortSignal,
): Promise<OpenInterestHistory> {
  return request(
    'GET',
    `/api/v1/futures/open-interest/${enc(base)}?days=${days}`,
    undefined,
    signal,
  )
}

export function fetchScreen(slug: string, signal?: AbortSignal): Promise<SavedScreen> {
  return request('GET', `/api/v1/screens/${enc(slug)}`, undefined, signal)
}

// Accounts. Sessions live in an HttpOnly cookie the browser sends itself.

/**
 * The signed-in user, `null` when signed out. Throws 503 when accounts are
 * off. Uses `/session`, which answers 200 when signed out, so visitors do
 * not get a 401 error in the console on every page load.
 */
export function fetchMe(): Promise<Me | null> {
  return request<Me | null>('GET', '/api/v1/session')
}

export const auth = {
  registerStart: (displayName: string) =>
    request<CreationOptionsJSON>('POST', '/api/v1/auth/register/start', {
      display_name: displayName,
    }),
  registerFinish: (credential: unknown, passkeyName: string) =>
    request<Me>('POST', '/api/v1/auth/register/finish', {
      credential,
      passkey_name: passkeyName,
    }),
  loginStart: () => request<RequestOptionsJSON>('POST', '/api/v1/auth/login/start'),
  loginFinish: (credential: unknown) =>
    request<Me>('POST', '/api/v1/auth/login/finish', { credential }),
  logout: () => request<void>('POST', '/api/v1/auth/logout'),
  methods: () => request<{ passkeys: boolean; email: boolean }>('GET', '/api/v1/auth/methods'),
  emailStart: (email: string) => request<void>('POST', '/api/v1/auth/email/start', { email }),
  emailFinish: (proof: EmailProof) => request<Me>('POST', '/api/v1/auth/email/finish', proof),
}

export const account = {
  rename: (displayName: string) =>
    request<Me>('PATCH', '/api/v1/me', { display_name: displayName }),
  remove: () => request<void>('DELETE', '/api/v1/me'),
  signOutEverywhere: () => request<void>('POST', '/api/v1/me/sign-out-everywhere'),
  passkeyStart: () => request<CreationOptionsJSON>('POST', '/api/v1/me/passkeys/start'),
  passkeyFinish: (credential: unknown, name: string) =>
    request<Me>('POST', '/api/v1/me/passkeys/finish', { credential, name }),
  removePasskey: (id: string) => request<Me>('DELETE', `/api/v1/me/passkeys/${enc(id)}`),
  addEmail: (email: string) => request<void>('POST', '/api/v1/me/email', { email }),
  verifyEmail: (proof: { token: string } | { code: string }) =>
    request<Me>('POST', '/api/v1/me/email/verify', proof),
  removeEmail: () => request<Me>('DELETE', '/api/v1/me/email'),
  screens: () => request<SavedScreen[]>('GET', '/api/v1/me/screens'),
  removeScreen: (slug: string) => request<void>('DELETE', `/api/v1/me/screens/${enc(slug)}`),
}

/** Small JSON documents synced to the account (watchlist, layout, drawings). */
export const userData = {
  async get(key: string): Promise<unknown> {
    try {
      return await request<unknown>('GET', `/api/v1/me/data/${enc(key)}`)
    } catch (err) {
      if (err instanceof ApiError && err.status === 404) return undefined
      throw err
    }
  },
  put: (key: string, value: unknown) => request<void>('PUT', `/api/v1/me/data/${enc(key)}`, value),
  remove: (key: string) => request<void>('DELETE', `/api/v1/me/data/${enc(key)}`),
  keys: (prefix: string) => request<string[]>('GET', `/api/v1/me/data?prefix=${enc(prefix)}`),
}

export const alertsApi = {
  list: () => request<AlertInfo[]>('GET', '/api/v1/me/alerts'),
  create: (body: {
    name: string
    screen: Screen
    on_enter: boolean
    on_leave: boolean
    push?: boolean
    once?: boolean
    ends_at?: string | null
  }) => request<AlertInfo>('POST', '/api/v1/me/alerts', body),
  update: (
    id: string,
    patch: {
      on_enter?: boolean
      on_leave?: boolean
      active?: boolean
      push?: boolean
      webhook_url?: string | null
      once?: boolean
      ends_at?: string | null
    },
  ) => request<AlertInfo>('PATCH', `/api/v1/me/alerts/${enc(id)}`, patch),
  remove: (id: string) => request<void>('DELETE', `/api/v1/me/alerts/${enc(id)}`),
  events: (limit = 50) =>
    request<AlertEventInfo[]>('GET', `/api/v1/me/alerts/events?limit=${limit}`),
}

/** Web Push: the server's key and the browsers with push turned on. */
export const pushApi = {
  key: () => request<{ public_key: string }>('GET', '/api/v1/push/key'),
  devices: () => request<PushDevice[]>('GET', '/api/v1/me/push'),
  add: (sub: PushSubscriptionJSON & { label?: string }) =>
    request<PushDevice>('POST', '/api/v1/me/push', sub),
  removeEndpoint: (endpoint: string) => request<void>('DELETE', '/api/v1/me/push', { endpoint }),
  remove: (id: string) => request<void>('DELETE', `/api/v1/me/push/${enc(id)}`),
  test: () => request<{ sent: number; failed: number }>('POST', '/api/v1/me/push/test'),
}

/** WebSocket URL on the same origin as the page. */
export function streamUrl(): string {
  const scheme = window.location.protocol === 'https:' ? 'wss' : 'ws'
  return `${scheme}://${window.location.host}/ws`
}
