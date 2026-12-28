/**
 * Keeps the watchlist and column layout in step with the account while
 * signed in. On sign-in the two sides are merged once: watchlists are
 * combined so nothing starred anywhere is lost, and the account's column
 * layout wins when it has one. After that, every change is saved.
 */
import { userData } from '../../lib/api'
import { ALL_COLUMN_IDS } from '../screener/columnMeta'
import { isDefaultLayout, normalizeLayout } from '../screener/layout'
import { DEFAULT_LAYOUT, MAX_WATCHLIST, useScreenerStore } from '../screener/store'
import { makeSaver } from './saver'
import { useAccountStore } from './store'

const WATCHLIST = 'watchlist'
const COLUMNS = 'table.columns'

/** Account entries first, then ones only this browser had. */
export function mergeWatchlist(remote: unknown, local: readonly string[], max: number): string[] {
  const theirs = Array.isArray(remote)
    ? remote.filter((x): x is string => typeof x === 'string' && x.length <= 64)
    : []
  return [...new Set([...theirs, ...local])].slice(0, max)
}

const same = (a: readonly string[], b: readonly string[]) =>
  a.length === b.length && a.every((x, i) => x === b[i])

async function begin(isCurrent: () => boolean): Promise<() => void> {
  const [list, columns] = await Promise.all([userData.get(WATCHLIST), userData.get(COLUMNS)])
  if (!isCurrent()) return () => {}
  const screener = useScreenerStore.getState()

  const merged = mergeWatchlist(list, screener.watchlist, MAX_WATCHLIST)
  if (!same(merged, screener.watchlist)) screener.setWatchlist(merged)
  if (!Array.isArray(list) || !same(merged, list)) await userData.put(WATCHLIST, merged)

  if (columns != null) screener.setLayout(normalizeLayout(columns, ALL_COLUMN_IDS))
  else if (!isDefaultLayout(screener.layout, DEFAULT_LAYOUT)) {
    await userData.put(COLUMNS, screener.layout)
  }

  const watchlist = makeSaver(WATCHLIST)
  const layout = makeSaver(COLUMNS)
  const unsubscribe = useScreenerStore.subscribe((now, prev) => {
    if (now.watchlist !== prev.watchlist) watchlist.save(now.watchlist)
    // A layout from a shared link is only borrowed; do not save it.
    if (now.layout !== prev.layout && now.layoutOwned) layout.save(now.layout)
  })
  return () => {
    unsubscribe()
    watchlist.cancel()
    layout.cancel()
  }
}

let started = false

/** Call once at startup. Follows sign-in and sign-out from then on. */
export function startAccountSync(): void {
  if (started) return
  started = true
  let generation = 0
  let stop: (() => void) | null = null
  const follow = (signedIn: boolean) => {
    generation += 1
    stop?.()
    stop = null
    if (!signedIn) return
    const mine = generation
    begin(() => mine === generation)
      .then((fn) => {
        if (mine === generation) stop = fn
        else fn()
      })
      .catch(() => {
        // Sync is a convenience; this browser's copy keeps working.
      })
  }
  follow(useAccountStore.getState().status === 'signedIn')
  useAccountStore.subscribe((s, prev) => {
    if (s.status !== prev.status || s.me?.id !== prev.me?.id) follow(s.status === 'signedIn')
  })
}
