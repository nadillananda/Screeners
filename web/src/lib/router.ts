/**
 * Minimal URL state: `?chart=<pair>&tf=<interval>` opens a chart,
 * `?view=heatmap`, `?view=rsi` or `?view=futures` opens a market page and `?s=<slug>` loads a
 * shared screen. Back and forward work as expected.
 */
import { useSyncExternalStore } from 'react'
import type { Interval } from './protocol/Interval'

/** Market pages besides the screener. */
export type View = 'heatmap' | 'rsi' | 'futures'
const VIEWS: readonly string[] = ['heatmap', 'rsi', 'futures']

export interface Route {
  chart: string | null
  tf: Interval | null
  shared: string | null
  view: View | null
}

const INTERVALS = new Set(['1m', '5m', '15m', '30m', '1h', '4h', '1d', '1w'])
const EVENT = 'screeners:navigate'

function read(): Route {
  const p = new URLSearchParams(window.location.search)
  const tf = p.get('tf')
  const view = p.get('view')
  return {
    chart: p.get('chart'),
    tf: tf && INTERVALS.has(tf) ? (tf as Interval) : null,
    shared: p.get('s'),
    view: view && VIEWS.includes(view) ? (view as View) : null,
  }
}

let cached = read()
let cachedSearch = window.location.search

function snapshot(): Route {
  if (window.location.search !== cachedSearch) {
    cachedSearch = window.location.search
    cached = read()
  }
  return cached
}

function subscribe(fn: () => void): () => void {
  window.addEventListener('popstate', fn)
  window.addEventListener(EVENT, fn)
  return () => {
    window.removeEventListener('popstate', fn)
    window.removeEventListener(EVENT, fn)
  }
}

export function useRoute(): Route {
  return useSyncExternalStore(subscribe, snapshot)
}

export function hrefFor(route: Partial<Route>): string {
  const p = new URLSearchParams()
  if (route.chart) p.set('chart', route.chart)
  if (route.chart && route.tf) p.set('tf', route.tf)
  if (route.shared) p.set('s', route.shared)
  if (route.view && !route.chart) p.set('view', route.view)
  const q = p.toString()
  return q ? `?${q}` : window.location.pathname
}

/** Opens a same-site path such as `/?chart=binance:BTC-USDT`. */
export function openPath(path: string): void {
  const url = new URL(path, window.location.origin)
  if (url.origin !== window.location.origin) return
  window.history.pushState(null, '', url.search || url.pathname)
  window.dispatchEvent(new Event(EVENT))
}

export function navigate(route: Partial<Route>, opts: { replace?: boolean } = {}): void {
  const href = hrefFor(route)
  if (opts.replace) window.history.replaceState(null, '', href)
  else window.history.pushState(null, '', href)
  window.dispatchEvent(new Event(EVENT))
}
