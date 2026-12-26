import { create } from 'zustand'
import type { Interval } from '../../lib/protocol/Interval'
import { load, save } from '../../lib/storage'
import { DRAWING_COLORS, type Drawing, newId, type Tool } from './drawings/model'
import {
  cleanParams,
  defaultParams,
  type IndicatorInstance,
  type IndicatorKind,
  PALETTE,
  type Params,
} from './indicators/registry'
import {
  type ChartLayout,
  type ChartSettings,
  type ChartType,
  DEFAULT_LAYOUT,
  DEFAULT_SETTINGS,
  type LayoutCell,
  type ScaleMode,
} from './types'

const PREFS_KEY = 'screeners.chart.prefs'
/** Most pairs drawn over a chart at once. */
export const MAX_COMPARES = 3
/** Colors for compared pairs, apart from the indicator palette's first ones. */
export const COMPARE_COLORS = ['#f472b6', '#22c3c3', '#a3e635']
const drawingsKey = (pairId: string) => `screeners.drawings.${pairId}`
const HISTORY_LIMIT = 100

export interface Prefs {
  interval: Interval
  chartType: ChartType
  scaleMode: ScaleMode
  /** Price scale upside down. */
  invertScale: boolean
  indicators: IndicatorInstance[]
  magnet: boolean
  style: { color: string; width: number }
  settings: ChartSettings
  /** Pair ids drawn over every chart for comparison. */
  compares: string[]
  layout: ChartLayout
}

const DEFAULT_PREFS: Prefs = {
  interval: '1h',
  chartType: 'candles',
  scaleMode: 'normal',
  invertScale: false,
  indicators: [
    { id: 'vol', kind: 'volume', params: {}, color: PALETTE[0] as string, visible: true },
    {
      id: 'ema20',
      kind: 'ema',
      params: { period: 20 },
      color: PALETTE[0] as string,
      visible: true,
    },
    {
      id: 'ema50',
      kind: 'ema',
      params: { period: 50 },
      color: PALETTE[1] as string,
      visible: true,
    },
  ],
  magnet: false,
  style: { color: DRAWING_COLORS[0] as string, width: 2 },
  settings: DEFAULT_SETTINGS,
  compares: [],
  layout: DEFAULT_LAYOUT,
}

export interface ChartState extends Prefs {
  pairId: string | null
  tool: Tool
  hidden: boolean
  locked: boolean
  drawings: Drawing[]
  selectedId: string | null
  past: Drawing[][]
  future: Drawing[][]

  openPair: (pairId: string) => void
  setInterval: (interval: Interval) => void
  setChartType: (type: ChartType) => void
  setScaleMode: (mode: ScaleMode) => void
  toggleInvert: () => void
  setLayout: (patch: Partial<ChartLayout>) => void
  setCell: (index: number, patch: Partial<LayoutCell>) => void
  addCompare: (pairId: string) => void
  removeCompare: (pairId: string) => void
  setSettings: (patch: Partial<ChartSettings>) => void
  addIndicator: (kind: IndicatorKind) => void
  updateIndicator: (
    id: string,
    patch: { params?: Params; visible?: boolean; color?: string },
  ) => void
  removeIndicator: (id: string) => void
  setTool: (tool: Tool) => void
  toggleMagnet: () => void
  toggleHidden: () => void
  toggleLocked: () => void
  setStyle: (style: Partial<Prefs['style']>) => void
  addDrawing: (d: Drawing) => void
  updateDrawing: (d: Drawing) => void
  removeDrawing: (id: string) => void
  /** Copies a drawing a few bars to the right and selects the copy. */
  cloneDrawing: (id: string, stepSeconds: number) => void
  clearDrawings: () => void
  /** Prefs from the account. Already checked by the caller. */
  applyPrefs: (prefs: Partial<Prefs>) => void
  /** Drawings from the account for the open pair, replacing this browser's. */
  replaceDrawings: (pairId: string, drawings: Drawing[]) => void
  select: (id: string | null) => void
  undo: () => void
  redo: () => void
}

export const useChartStore = create<ChartState>()((set, get) => {
  /** Records the current drawings for undo, then applies the change. */
  const commit = (next: Drawing[], extra: Partial<ChartState> = {}) =>
    set((s) => ({
      past: [...s.past, s.drawings].slice(-HISTORY_LIMIT),
      future: [],
      drawings: next,
      ...extra,
    }))

  return {
    ...DEFAULT_PREFS,
    ...load<Partial<Prefs>>(PREFS_KEY, {}),
    settings: { ...DEFAULT_SETTINGS, ...load<Partial<Prefs>>(PREFS_KEY, {}).settings },
    layout: { ...DEFAULT_LAYOUT, ...load<Partial<Prefs>>(PREFS_KEY, {}).layout },
    pairId: null,
    tool: 'cursor',
    hidden: false,
    locked: false,
    drawings: [],
    selectedId: null,
    past: [],
    future: [],

    openPair: (pairId) => {
      if (get().pairId === pairId) return
      set({
        pairId,
        drawings: load<Drawing[]>(drawingsKey(pairId), []),
        selectedId: null,
        past: [],
        future: [],
        tool: 'cursor',
      })
    },
    setInterval: (interval) => set({ interval }),
    setChartType: (chartType) => set({ chartType }),
    setScaleMode: (scaleMode) => set({ scaleMode }),
    toggleInvert: () => set((s) => ({ invertScale: !s.invertScale })),
    setLayout: (patch) => set((s) => ({ layout: { ...s.layout, ...patch } })),
    setCell: (index, patch) =>
      set((s) => ({
        layout: {
          ...s.layout,
          cells: s.layout.cells.map((c, i) => (i === index ? { ...c, ...patch } : c)),
        },
      })),
    addCompare: (pairId) =>
      set((s) =>
        s.compares.includes(pairId) || s.compares.length >= MAX_COMPARES
          ? s
          : { compares: [...s.compares, pairId] },
      ),
    removeCompare: (pairId) => set((s) => ({ compares: s.compares.filter((p) => p !== pairId) })),
    setSettings: (patch) => set((s) => ({ settings: { ...s.settings, ...patch } })),
    addIndicator: (kind) =>
      set((s) => {
        const used = new Set(s.indicators.map((i) => i.color))
        const color = PALETTE.find((c) => !used.has(c)) ?? (PALETTE[0] as string)
        return {
          indicators: [
            ...s.indicators,
            { id: newId(), kind, params: defaultParams(kind), color, visible: true },
          ],
        }
      }),
    updateIndicator: (id, patch) =>
      set((s) => ({
        indicators: s.indicators.map((i) =>
          i.id === id
            ? {
                ...i,
                ...patch,
                params: patch.params ? cleanParams(i.kind, patch.params) : i.params,
              }
            : i,
        ),
      })),
    removeIndicator: (id) => set((s) => ({ indicators: s.indicators.filter((i) => i.id !== id) })),
    setTool: (tool) => set({ tool, selectedId: tool === 'cursor' ? get().selectedId : null }),
    toggleMagnet: () => set((s) => ({ magnet: !s.magnet })),
    toggleHidden: () => set((s) => ({ hidden: !s.hidden, selectedId: null })),
    toggleLocked: () => set((s) => ({ locked: !s.locked })),
    setStyle: (style) => {
      const s = get()
      const next = { ...s.style, ...style }
      set({ style: next })
      // Restyle the selected drawing too, as one undo step.
      const sel = s.drawings.find((d) => d.id === s.selectedId)
      if (sel) {
        commit(s.drawings.map((d) => (d.id === sel.id ? { ...d, ...style } : d)))
      }
    },
    addDrawing: (d) => commit([...get().drawings, d]),
    updateDrawing: (d) => commit(get().drawings.map((x) => (x.id === d.id ? d : x))),
    removeDrawing: (id) =>
      commit(
        get().drawings.filter((d) => d.id !== id),
        { selectedId: null },
      ),
    cloneDrawing: (id, stepSeconds) => {
      const d = get().drawings.find((x) => x.id === id)
      if (!d) return
      const copy: Drawing = {
        ...d,
        id: newId(),
        locked: false,
        hidden: false,
        anchors: d.anchors.map((a) => ({ time: a.time + 5 * stepSeconds, price: a.price })),
      }
      commit([...get().drawings, copy], { selectedId: copy.id })
    },
    clearDrawings: () => commit([], { selectedId: null }),
    applyPrefs: (prefs) => set(prefs),
    replaceDrawings: (pairId, drawings) => {
      if (get().pairId !== pairId) return
      set({ drawings, selectedId: null, past: [], future: [] })
    },
    select: (selectedId) => set({ selectedId }),
    undo: () =>
      set((s) => {
        const prev = s.past[s.past.length - 1]
        if (!prev) return s
        return {
          past: s.past.slice(0, -1),
          future: [s.drawings, ...s.future],
          drawings: prev,
          selectedId: null,
        }
      }),
    redo: () =>
      set((s) => {
        const [next, ...rest] = s.future
        if (!next) return s
        return { past: [...s.past, s.drawings], future: rest, drawings: next, selectedId: null }
      }),
  }
})

export function prefsOf(s: ChartState): Prefs {
  return {
    interval: s.interval,
    chartType: s.chartType,
    scaleMode: s.scaleMode,
    invertScale: s.invertScale,
    indicators: s.indicators,
    magnet: s.magnet,
    style: s.style,
    settings: s.settings,
    compares: s.compares,
    layout: s.layout,
  }
}

export function prefsChanged(s: ChartState, prev: ChartState): boolean {
  return (
    s.interval !== prev.interval ||
    s.chartType !== prev.chartType ||
    s.scaleMode !== prev.scaleMode ||
    s.invertScale !== prev.invertScale ||
    s.indicators !== prev.indicators ||
    s.magnet !== prev.magnet ||
    s.style !== prev.style ||
    s.settings !== prev.settings ||
    s.compares !== prev.compares ||
    s.layout !== prev.layout
  )
}

// Persist preferences and per-pair drawings whenever they change.
useChartStore.subscribe((s, prev) => {
  if (prefsChanged(s, prev)) save(PREFS_KEY, prefsOf(s))
  if (s.pairId && s.drawings !== prev.drawings && s.pairId === prev.pairId) {
    save(drawingsKey(s.pairId), s.drawings)
  }
})
