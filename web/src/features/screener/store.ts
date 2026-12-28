import { create } from 'zustand'
import type { Preset } from '../../lib/api'
import type { Condition } from '../../lib/protocol/Condition'
import type { Exchange } from '../../lib/protocol/Exchange'
import type { Field } from '../../lib/protocol/Field'
import type { MarketSummary } from '../../lib/protocol/MarketSummary'
import type { Row } from '../../lib/protocol/Row'
import type { Screen } from '../../lib/protocol/Screen'
import { load, save } from '../../lib/storage'
import type { LatencyStats } from '../../workers/latency'
import type { StreamStatus } from '../../workers/messages'
import { ADDED_HIDDEN, ALL_COLUMN_IDS, LAYOUT_VERSION } from './columnMeta'
import { DEFAULT_SCREEN, isField, MAX_CONDITIONS, MAX_ROWS } from './fields'
import {
  type ColumnLayout,
  EMPTY_LAYOUT,
  moveColumn,
  normalizeLayout,
  orderedIds,
  resizeColumn,
  toggleHidden,
  withAddedHidden,
} from './layout'

const WATCHLIST_KEY = 'screeners.watchlist'
const LAYOUT_KEY = 'screeners.columns'
/** Before column order and widths, only hidden columns were saved. */
const OLD_HIDDEN_KEY = 'screeners.hiddenColumns'
/** Matches nothing; used when the watchlist view is open but empty. */
const NO_MATCH = ['none:none-none']
export const MAX_WATCHLIST = 300

/**
 * A layout read from storage, an account or a link: known columns only, and
 * the columns added since it was saved start hidden.
 */
export function readLayout(raw: unknown): ColumnLayout {
  return withAddedHidden(normalizeLayout(raw, ALL_COLUMN_IDS), ADDED_HIDDEN, LAYOUT_VERSION)
}

/** The columns a first-time visitor sees. */
export const DEFAULT_LAYOUT: ColumnLayout = readLayout(EMPTY_LAYOUT)

function savedLayout(): ColumnLayout {
  const stored = load<unknown>(LAYOUT_KEY, null)
  if (stored != null) return readLayout(stored)
  const old = load<unknown>(OLD_HIDDEN_KEY, null)
  return old != null ? readLayout({ hidden: old }) : DEFAULT_LAYOUT
}

export type View = 'all' | 'watchlist'

interface ScreenerState {
  /** The screen as the user built it, before the view and search apply. */
  base: Screen
  /** What is sent to the server: `base` plus view and search. */
  screen: Screen
  /**
   * A market page's own screen, sent instead of `screen` while the page is
   * open (the heatmap wants the top coins, not the user's filters).
   */
  pageScreen: Screen | null
  activePreset: string | null
  sharedName: string | null
  view: View
  search: string
  watchlist: string[]
  layout: ColumnLayout
  /**
   * False while showing a layout from a shared link: it is used for this
   * visit but not saved over the user's own until they change a column.
   */
  layoutOwned: boolean
  rows: Row[]
  total: number
  /** A table has arrived since the page loaded. */
  loaded: boolean
  /** A table has arrived since the stream last (re)connected. */
  fresh: boolean
  /** When the live connection dropped, for the offline notice. */
  lostAt: number | null
  status: StreamStatus
  /** Delay from the exchange to this screen, once measured. */
  latency: LatencyStats | null
  error: string | null
  summary: MarketSummary | null

  applyPreset: (preset: Preset) => void
  loadShared: (name: string, screen: Screen, layout?: unknown) => void
  setQuotes: (quotes: string[]) => void
  /** Opens or closes a market page's screen. Clears rows from the other one. */
  setPageScreen: (screen: Screen | null) => void
  setHideStables: (hide: boolean) => void
  /** One row per coin instead of one per pair. */
  setGroupByCoin: (group: boolean) => void
  /** Rows to ask for; "Show more" raises it. Keeps the preset selected. */
  setLimit: (limit: number) => void
  setExchanges: (exchanges: Exchange[]) => void
  addCondition: (condition: Condition) => void
  removeCondition: (index: number) => void
  clearConditions: () => void
  toggleSort: (field: Field) => void
  setView: (view: View) => void
  setSearch: (search: string) => void
  toggleWatch: (id: string) => void
  /** Replaces the watchlist, e.g. with the copy synced to the account. */
  setWatchlist: (ids: string[]) => void
  toggleColumn: (id: string) => void
  /** Shows or hides several columns at once, such as a whole group. */
  setColumnsHidden: (ids: readonly string[], hidden: boolean) => void
  setCompact: (compact: boolean) => void
  moveColumn: (id: string, toIndex: number) => void
  resizeColumn: (id: string, width: number | null) => void
  resetColumns: () => void
  /** Applies a layout from the account. */
  setLayout: (layout: ColumnLayout) => void
  receiveRows: (rows: Row[], total: number) => void
  setStatus: (status: StreamStatus) => void
  setLatency: (latency: LatencyStats) => void
  setError: (message: string | null) => void
  setSummary: (summary: MarketSummary) => void
}

/**
 * The fields of the columns on screen, sorted so that moving a column does
 * not count as a change. The server sends only these with each row.
 */
export function shownFields(layout: ColumnLayout): Field[] {
  return orderedIds(ALL_COLUMN_IDS, layout)
    .filter((id) => !layout.hidden.includes(id) && isField(id))
    .sort() as Field[]
}

function compose(
  base: Screen,
  view: View,
  search: string,
  watchlist: string[],
  layout: ColumnLayout,
): Screen {
  const ids = view === 'watchlist' ? (watchlist.length > 0 ? watchlist : NO_MATCH) : []
  const text = search.trim()
  return {
    ...base,
    ids,
    search: text ? text.slice(0, 24) : undefined,
    columns: shownFields(layout),
  }
}

export const useScreenerStore = create<ScreenerState>()((set, get) => {
  const watchlist = load<string[]>(WATCHLIST_KEY, [])
  /** Applies a change to the user's screen and recomputes what gets sent. */
  const update = (patch: Partial<ScreenerState>) => {
    const s = { ...get(), ...patch }
    const next = compose(s.base, s.view, s.search, s.watchlist, s.layout)
    // Keep the same object when nothing that matters changed (a column was
    // moved or resized), so the stream does not subscribe again.
    const same = JSON.stringify(next) === JSON.stringify(s.screen)
    set({ ...patch, screen: same ? s.screen : next })
  }
  const edit = (change: (s: Screen) => Screen) =>
    update({ base: change(get().base), activePreset: null, sharedName: null, error: null })
  const changeLayout = (change: (l: ColumnLayout) => ColumnLayout) => {
    const layout = change(get().layout)
    save(LAYOUT_KEY, layout)
    update({ layout, layoutOwned: true })
  }

  const layout = savedLayout()
  return {
    base: DEFAULT_SCREEN,
    screen: compose(DEFAULT_SCREEN, 'all', '', watchlist, layout),
    pageScreen: null,
    activePreset: 'top-gainers',
    sharedName: null,
    view: 'all',
    search: '',
    watchlist,
    layout,
    layoutOwned: true,
    rows: [],
    total: 0,
    loaded: false,
    fresh: false,
    lostAt: null,
    status: 'connecting',
    latency: null,
    error: null,
    summary: null,

    applyPreset: (preset) =>
      update({ base: preset.screen, activePreset: preset.slug, sharedName: null, error: null }),
    loadShared: (name, screen, layout) => {
      update({
        // Older shared links predate the exchange filter.
        base: {
          ...screen,
          exchanges: screen.exchanges ?? [],
          hide_stables: screen.hide_stables ?? false,
          group_by_coin: screen.group_by_coin ?? false,
          ids: [],
          search: undefined,
        },
        activePreset: null,
        sharedName: name,
      })
      if (layout != null) {
        update({ layout: readLayout(layout), layoutOwned: false })
      }
    },
    setQuotes: (quotes) => edit((s) => ({ ...s, quotes })),
    setPageScreen: (pageScreen) => {
      if (JSON.stringify(pageScreen) === JSON.stringify(get().pageScreen)) return
      set({ pageScreen, rows: [], total: 0 })
    },
    setHideStables: (hide) => edit((s) => ({ ...s, hide_stables: hide })),
    setGroupByCoin: (group) => edit((s) => ({ ...s, group_by_coin: group })),
    setLimit: (limit) =>
      update({ base: { ...get().base, limit: Math.max(1, Math.min(MAX_ROWS, limit)) } }),
    setExchanges: (exchanges) => edit((s) => ({ ...s, exchanges })),
    addCondition: (condition) =>
      edit((s) =>
        s.conditions.length >= MAX_CONDITIONS
          ? s
          : { ...s, conditions: [...s.conditions, condition] },
      ),
    removeCondition: (index) =>
      edit((s) => ({ ...s, conditions: s.conditions.filter((_, i) => i !== index) })),
    clearConditions: () => edit((s) => ({ ...s, conditions: [] })),
    toggleSort: (field) =>
      edit((s) => ({
        ...s,
        sort: { field, dir: s.sort.field === field && s.sort.dir === 'desc' ? 'asc' : 'desc' },
      })),
    setView: (view) => update({ view }),
    setSearch: (search) => update({ search }),
    toggleWatch: (id) => {
      const list = get().watchlist
      const next = list.includes(id)
        ? list.filter((x) => x !== id)
        : [...list, id].slice(-MAX_WATCHLIST)
      save(WATCHLIST_KEY, next)
      update({ watchlist: next })
    },
    setWatchlist: (ids) => {
      const next = [...new Set(ids)].slice(-MAX_WATCHLIST)
      save(WATCHLIST_KEY, next)
      update({ watchlist: next })
    },
    toggleColumn: (id) => changeLayout((l) => toggleHidden(l, id)),
    setCompact: (compact) =>
      changeLayout((l) => {
        const { density: _, ...rest } = l
        return compact ? { ...rest, density: 'compact' } : rest
      }),
    setColumnsHidden: (ids, hidden) =>
      changeLayout((l) => ({
        ...l,
        hidden: hidden
          ? [...new Set([...l.hidden, ...ids])]
          : l.hidden.filter((x) => !ids.includes(x)),
      })),
    moveColumn: (id, toIndex) => changeLayout((l) => moveColumn(l, ALL_COLUMN_IDS, id, toIndex)),
    resizeColumn: (id, width) => changeLayout((l) => resizeColumn(l, id, width)),
    resetColumns: () => changeLayout(() => DEFAULT_LAYOUT),
    setLayout: (layout) => {
      const clean = readLayout(layout)
      save(LAYOUT_KEY, clean)
      update({ layout: clean, layoutOwned: true })
    },
    receiveRows: (rows, total) => set({ rows, total, loaded: true, fresh: true, lostAt: null }),
    setLatency: (latency) => set({ latency }),
    setStatus: (status) =>
      set((s) =>
        status === 'live'
          ? { status }
          : { status, fresh: false, lostAt: s.loaded ? (s.lostAt ?? Date.now()) : null },
      ),
    setError: (error) => set({ error }),
    setSummary: (summary) => set({ summary }),
  }
})
