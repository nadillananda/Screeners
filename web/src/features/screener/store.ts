import { create } from 'zustand'
import type { Preset } from '../../lib/api'
import type { Condition } from '../../lib/protocol/Condition'
import type { Field } from '../../lib/protocol/Field'
import type { MarketSummary } from '../../lib/protocol/MarketSummary'
import type { Row } from '../../lib/protocol/Row'
import type { Screen } from '../../lib/protocol/Screen'
import { load, save } from '../../lib/storage'
import type { StreamStatus } from '../../workers/messages'
import { DEFAULT_SCREEN, MAX_CONDITIONS } from './fields'

const WATCHLIST_KEY = 'screeners.watchlist'
const COLUMNS_KEY = 'screeners.hiddenColumns'
/** Matches nothing; used when the watchlist view is open but empty. */
const NO_MATCH = ['none:none-none']
const MAX_WATCHLIST = 300

export type View = 'all' | 'watchlist'

interface ScreenerState {
  /** The screen as the user built it, before the view and search apply. */
  base: Screen
  /** What is sent to the server: `base` plus view and search. */
  screen: Screen
  activePreset: string | null
  sharedName: string | null
  view: View
  search: string
  watchlist: string[]
  hiddenColumns: string[]
  rows: Row[]
  total: number
  status: StreamStatus
  error: string | null
  summary: MarketSummary | null

  applyPreset: (preset: Preset) => void
  loadShared: (name: string, screen: Screen) => void
  setQuotes: (quotes: string[]) => void
  addCondition: (condition: Condition) => void
  removeCondition: (index: number) => void
  clearConditions: () => void
  toggleSort: (field: Field) => void
  setView: (view: View) => void
  setSearch: (search: string) => void
  toggleWatch: (id: string) => void
  toggleColumn: (id: string) => void
  receiveRows: (rows: Row[], total: number) => void
  setStatus: (status: StreamStatus) => void
  setError: (message: string | null) => void
  setSummary: (summary: MarketSummary) => void
}

function compose(base: Screen, view: View, search: string, watchlist: string[]): Screen {
  const ids = view === 'watchlist' ? (watchlist.length > 0 ? watchlist : NO_MATCH) : []
  const text = search.trim()
  return { ...base, ids, search: text ? text.slice(0, 24) : undefined }
}

export const useScreenerStore = create<ScreenerState>()((set, get) => {
  const watchlist = load<string[]>(WATCHLIST_KEY, [])
  /** Applies a change to the user's screen and recomputes what gets sent. */
  const update = (patch: Partial<ScreenerState>) => {
    const s = { ...get(), ...patch }
    set({ ...patch, screen: compose(s.base, s.view, s.search, s.watchlist) })
  }
  const edit = (change: (s: Screen) => Screen) =>
    update({ base: change(get().base), activePreset: null, sharedName: null, error: null })

  return {
    base: DEFAULT_SCREEN,
    screen: compose(DEFAULT_SCREEN, 'all', '', watchlist),
    activePreset: 'top-gainers',
    sharedName: null,
    view: 'all',
    search: '',
    watchlist,
    hiddenColumns: load<string[]>(COLUMNS_KEY, []),
    rows: [],
    total: 0,
    status: 'connecting',
    error: null,
    summary: null,

    applyPreset: (preset) =>
      update({ base: preset.screen, activePreset: preset.slug, sharedName: null, error: null }),
    loadShared: (name, screen) =>
      update({
        base: { ...screen, ids: [], search: undefined },
        activePreset: null,
        sharedName: name,
      }),
    setQuotes: (quotes) => edit((s) => ({ ...s, quotes })),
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
    toggleColumn: (id) => {
      const hidden = get().hiddenColumns
      const next = hidden.includes(id) ? hidden.filter((x) => x !== id) : [...hidden, id]
      save(COLUMNS_KEY, next)
      set({ hiddenColumns: next })
    },
    receiveRows: (rows, total) => set({ rows, total }),
    setStatus: (status) => set({ status }),
    setError: (error) => set({ error }),
    setSummary: (summary) => set({ summary }),
  }
})
