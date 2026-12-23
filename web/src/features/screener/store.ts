import { create } from 'zustand'
import type { Preset } from '../../lib/api'
import type { Condition } from '../../lib/protocol/Condition'
import type { Field } from '../../lib/protocol/Field'
import type { Row } from '../../lib/protocol/Row'
import type { Screen } from '../../lib/protocol/Screen'
import type { StreamStatus } from '../../workers/messages'
import { DEFAULT_SCREEN, MAX_CONDITIONS } from './fields'

interface ScreenerState {
  screen: Screen
  /** Slug of the preset the screen came from, cleared on any manual edit. */
  activePreset: string | null
  rows: Row[]
  total: number
  status: StreamStatus
  error: string | null

  applyPreset: (preset: Preset) => void
  setQuotes: (quotes: string[]) => void
  addCondition: (condition: Condition) => void
  removeCondition: (index: number) => void
  toggleSort: (field: Field) => void
  receiveRows: (rows: Row[], total: number) => void
  setStatus: (status: StreamStatus) => void
  setError: (message: string | null) => void
}

export const useScreenerStore = create<ScreenerState>()((set) => {
  const edit = (change: (s: Screen) => Screen) =>
    set((state) => ({ screen: change(state.screen), activePreset: null, error: null }))

  return {
    screen: DEFAULT_SCREEN,
    activePreset: 'top-gainers',
    rows: [],
    total: 0,
    status: 'connecting',
    error: null,

    applyPreset: (preset) => set({ screen: preset.screen, activePreset: preset.slug, error: null }),
    setQuotes: (quotes) => edit((s) => ({ ...s, quotes })),
    addCondition: (condition) =>
      edit((s) =>
        s.conditions.length >= MAX_CONDITIONS
          ? s
          : { ...s, conditions: [...s.conditions, condition] },
      ),
    removeCondition: (index) =>
      edit((s) => ({ ...s, conditions: s.conditions.filter((_, i) => i !== index) })),
    toggleSort: (field) =>
      edit((s) => ({
        ...s,
        sort: {
          field,
          dir: s.sort.field === field && s.sort.dir === 'desc' ? 'asc' : 'desc',
        },
      })),
    receiveRows: (rows, total) => set({ rows, total }),
    setStatus: (status) => set({ status }),
    setError: (error) => set({ error }),
  }
})
