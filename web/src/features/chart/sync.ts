/**
 * Chart settings and drawings follow the account while signed in. The
 * account copy wins on sign-in and when a coin's chart opens; this
 * browser's copy is uploaded when the account has none yet.
 */
import { userData } from '../../lib/api'
import type { Interval } from '../../lib/protocol/Interval'
import { makeSaver, type Saver } from '../account/saver'
import { useAccountStore } from '../account/store'
import { type Drawing, TOOLS, type ToolKind } from './drawings/model'
import { cleanParams, INDICATORS, type IndicatorKind } from './indicators/registry'
import { MAX_COMPARES, type Prefs, prefsChanged, prefsOf, useChartStore } from './store'
import {
  CHART_TYPES,
  type ChartLayout,
  type ChartSettings,
  type ChartType,
  DEFAULT_LAYOUT,
  DEFAULT_SETTINGS,
  INTERVALS,
  LAYOUTS,
  type LayoutMode,
  SCALE_MODES,
  type ScaleMode,
} from './types'

const PREFS = 'chart.prefs'
const drawingsKey = (pairId: string) => `drawings:${pairId}`
const MAX_DRAWINGS = 500
const MAX_INDICATORS = 20

const TYPES = new Set<string>(CHART_TYPES.map((t) => t.value))
const KINDS = new Set<string>(TOOLS.map((t) => t.kind))
const COLOR = /^#[0-9a-f]{3,8}$/i

const isObject = (v: unknown): v is Record<string, unknown> => v != null && typeof v === 'object'
const isNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v)

/** Keeps the settings that are valid; anything else falls back to this browser's. */
export function cleanPrefs(raw: unknown): Partial<Prefs> {
  if (!isObject(raw)) return {}
  const out: Partial<Prefs> = {}
  if (INTERVALS.some((i) => i.value === raw.interval)) out.interval = raw.interval as Interval
  if (TYPES.has(String(raw.chartType))) out.chartType = raw.chartType as ChartType
  if (SCALE_MODES.includes(raw.scaleMode as ScaleMode)) out.scaleMode = raw.scaleMode as ScaleMode
  if (typeof raw.invertScale === 'boolean') out.invertScale = raw.invertScale
  if (typeof raw.magnet === 'boolean') out.magnet = raw.magnet
  if (isObject(raw.settings)) out.settings = cleanSettings(raw.settings)
  if (isObject(raw.layout)) out.layout = cleanLayout(raw.layout)
  if (Array.isArray(raw.compares)) {
    out.compares = raw.compares
      .filter((p): p is string => typeof p === 'string' && PAIR_ID.test(p))
      .slice(0, MAX_COMPARES)
  }
  if (isObject(raw.style) && COLOR.test(String(raw.style.color)) && isNum(raw.style.width)) {
    out.style = {
      color: String(raw.style.color),
      width: Math.min(4, Math.max(1, Math.round(raw.style.width))),
    }
  }
  if (Array.isArray(raw.indicators)) {
    out.indicators = raw.indicators
      .filter(isObject)
      .filter((i) => typeof i.id === 'string' && Object.hasOwn(INDICATORS, String(i.kind)))
      .slice(0, MAX_INDICATORS)
      .map((i) => {
        const kind = i.kind as IndicatorKind
        return {
          id: String(i.id),
          kind,
          params: cleanParams(kind, isObject(i.params) ? (i.params as Record<string, number>) : {}),
          color: COLOR.test(String(i.color)) ? String(i.color) : '#4c9dff',
          visible: i.visible !== false,
        }
      })
  }
  return out
}

const PAIR_ID = /^[a-z]+:[A-Za-z0-9.]+-[A-Za-z0-9.]+$/

function cleanLayout(raw: Record<string, unknown>): ChartLayout {
  const mode = LAYOUTS.some((l) => l.value === raw.mode) ? (raw.mode as LayoutMode) : '1'
  const cells = DEFAULT_LAYOUT.cells.map((fallback, i) => {
    const c = Array.isArray(raw.cells) ? raw.cells[i] : null
    if (!isObject(c)) return fallback
    return {
      pairId: typeof c.pairId === 'string' && PAIR_ID.test(c.pairId) ? c.pairId : null,
      interval: INTERVALS.some((x) => x.value === c.interval)
        ? (c.interval as Interval)
        : fallback.interval,
    }
  })
  return { mode, cells, syncCrosshair: raw.syncCrosshair !== false }
}

function cleanSettings(raw: Record<string, unknown>): ChartSettings {
  const flag = (key: keyof ChartSettings) =>
    typeof raw[key] === 'boolean' ? (raw[key] as boolean) : (DEFAULT_SETTINGS[key] as boolean)
  return {
    timeZone: raw.timeZone === 'utc' ? 'utc' : 'local',
    crosshair: raw.crosshair === 'magnet' ? 'magnet' : 'normal',
    grid: flag('grid'),
    countdown: flag('countdown'),
    watermark: flag('watermark'),
    priceLine: flag('priceLine'),
  }
}

/** Valid drawings only, or `null` when the value is not a drawing list at all. */
export function cleanDrawings(raw: unknown): Drawing[] | null {
  if (!Array.isArray(raw)) return null
  return raw
    .filter(isObject)
    .filter(
      (d) =>
        typeof d.id === 'string' &&
        KINDS.has(String(d.kind)) &&
        Array.isArray(d.anchors) &&
        d.anchors.every((a) => isObject(a) && isNum(a.time) && isNum(a.price)),
    )
    .slice(0, MAX_DRAWINGS)
    .map((d) => ({
      id: String(d.id),
      kind: d.kind as ToolKind,
      anchors: (d.anchors as { time: number; price: number }[]).map((a) => ({
        time: a.time,
        price: a.price,
      })),
      color: COLOR.test(String(d.color)) ? String(d.color) : '#4c9dff',
      width: isNum(d.width) ? Math.min(4, Math.max(1, d.width)) : 2,
      ...(typeof d.text === 'string' ? { text: d.text.slice(0, 500) } : {}),
      ...(d.locked === true ? { locked: true } : {}),
      ...(d.hidden === true ? { hidden: true } : {}),
    }))
}

function begin(): () => void {
  let live = true
  // Set while applying account data, so it is not sent straight back.
  let applying = false
  const prefsSaver = makeSaver(PREFS)
  const drawingSavers = new Map<string, Saver>()
  const saverFor = (pairId: string) => {
    let saver = drawingSavers.get(pairId)
    if (!saver) {
      saver = makeSaver(drawingsKey(pairId), { removeWhenEmpty: true })
      drawingSavers.set(pairId, saver)
    }
    return saver
  }

  userData
    .get(PREFS)
    .then((remote) => {
      if (!live) return
      const prefs = cleanPrefs(remote)
      if (Object.keys(prefs).length > 0) {
        applying = true
        useChartStore.getState().applyPrefs(prefs)
        applying = false
      } else {
        prefsSaver.save(prefsOf(useChartStore.getState()))
      }
    })
    .catch(() => {})

  const pullDrawings = (pairId: string) => {
    userData
      .get(drawingsKey(pairId))
      .then((remote) => {
        const chart = useChartStore.getState()
        if (!live || chart.pairId !== pairId) return
        const drawings = cleanDrawings(remote)
        // Edits made while the request was out win over the account copy.
        if (drawings && chart.past.length === 0) {
          applying = true
          chart.replaceDrawings(pairId, drawings)
          applying = false
        } else if (chart.drawings.length > 0) {
          saverFor(pairId).save(chart.drawings)
        }
      })
      .catch(() => {})
  }

  const open = useChartStore.getState().pairId
  if (open) pullDrawings(open)

  const unsubscribe = useChartStore.subscribe((s, prev) => {
    if (applying) return
    if (s.pairId && s.pairId !== prev.pairId) pullDrawings(s.pairId)
    if (prefsChanged(s, prev)) prefsSaver.save(prefsOf(s))
    if (s.pairId && s.pairId === prev.pairId && s.drawings !== prev.drawings) {
      saverFor(s.pairId).save(s.drawings)
    }
  })

  return () => {
    live = false
    unsubscribe()
    prefsSaver.cancel()
    for (const saver of drawingSavers.values()) saver.cancel()
  }
}

let started = false

/** Called by the chart page. Safe to call more than once. */
export function startChartSync(): void {
  if (started) return
  started = true
  let stop: (() => void) | null = null
  const follow = (signedIn: boolean) => {
    stop?.()
    stop = signedIn ? begin() : null
  }
  follow(useAccountStore.getState().status === 'signedIn')
  useAccountStore.subscribe((s, prev) => {
    if (s.status !== prev.status || s.me?.id !== prev.me?.id) follow(s.status === 'signedIn')
  })
}
