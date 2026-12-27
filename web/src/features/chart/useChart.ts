import { type RefObject, useEffect, useRef, useState } from 'react'
import { ApiError, fetchCandles } from '../../lib/api'
import { exchangeName } from '../../lib/exchanges'
import { splitPair } from '../../lib/format'
import type { Exchange } from '../../lib/protocol/Exchange'
import type { Interval } from '../../lib/protocol/Interval'
import { stream } from '../../lib/stream'
import { useThemeVersion } from '../../lib/theme'
import { ChartController } from './chartController'
import { readChartTheme } from './chartTheme'
import { DrawingInteraction } from './drawings/interaction'
import type { Drawing } from './drawings/model'
import type { Pt } from './drawings/shapes'
import { COMPARE_COLORS, useChartStore } from './store'
import { INTERVALS, intervalSeconds, toBar } from './types'

const PAGE = 500

export interface ChartStatus {
  loading: boolean
  error: string | null
  /** The exchange does not list this pair (HTTP 404), so retrying cannot help. */
  notFound?: boolean
}

/**
 * Creates the chart in `container`, keeps it in sync with the chart store,
 * loads history (and older pages on scroll), and applies live candles.
 */
export function useChart(
  container: RefObject<HTMLDivElement | null>,
  pairId: string,
  interval: Interval,
  onEditText: (d: Drawing, at: Pt) => void,
  /** Bump to force a reload, e.g. after an error. */
  reload = 0,
) {
  const [ctrl, setCtrl] = useState<ChartController | null>(null)
  const [status, setStatus] = useState<ChartStatus>({ loading: true, error: null })
  const interaction = useRef<DrawingInteraction | null>(null)
  const editText = useRef(onEditText)
  editText.current = onEditText
  const themeVersion = useThemeVersion()

  // One chart instance for the lifetime of the page.
  useEffect(() => {
    const el = container.current
    if (!el) return
    const c = new ChartController(el, readChartTheme())
    const store = useChartStore.getState
    interaction.current = new DrawingInteraction(el, c.chart, c.series, c.layer, {
      tool: () => store().tool,
      magnet: () => store().magnet,
      locked: () => store().locked,
      style: () => store().style,
      bars: () => c.data,
      onCreate: (d) => store().addDrawing(d),
      onCommit: (d) => store().updateDrawing(d),
      onSelect: (id) => store().select(id),
      onToolDone: () => store().setTool('cursor'),
      onEditText: (d, at) => editText.current(d, at),
    })
    setCtrl(c)
    return () => {
      interaction.current?.destroy()
      interaction.current = null
      c.destroy()
      setCtrl(null)
    }
  }, [container])

  // Store -> chart.
  useEffect(() => {
    if (!ctrl) return
    const apply = (
      s = useChartStore.getState(),
      prev?: ReturnType<typeof useChartStore.getState>,
    ) => {
      if (!prev || s.chartType !== prev.chartType) {
        ctrl.setType(s.chartType)
        interaction.current?.setSeries(ctrl.series)
      }
      if (!prev || s.scaleMode !== prev.scaleMode) ctrl.setScaleMode(s.scaleMode)
      if (!prev || s.invertScale !== prev.invertScale) ctrl.setInvert(s.invertScale)
      if (!prev || s.settings !== prev.settings) ctrl.setSettings(s.settings)
      if (!prev || s.indicators !== prev.indicators) ctrl.setIndicators(s.indicators)
      if (!prev || s.drawings !== prev.drawings) ctrl.layer.setDrawings(s.drawings)
      if (!prev || s.hidden !== prev.hidden) ctrl.layer.setHidden(s.hidden)
      if (!prev || s.selectedId !== prev.selectedId) {
        ctrl.layer.selectedId = s.selectedId
        ctrl.layer.refresh()
      }
      // Picking another tool drops a drawing that is still being placed.
      if (prev && s.tool !== prev.tool) interaction.current?.cancel()
    }
    apply()
    return useChartStore.subscribe((s, prev) => apply(s, prev))
  }, [ctrl])

  useEffect(() => {
    if (ctrl && themeVersion > 0) ctrl.setTheme(readChartTheme())
  }, [ctrl, themeVersion])

  // Pairs compared on the chart: their history, then live candles.
  const compares = useChartStore((s) => s.compares)
  const compareKey = compares.filter((p) => p !== pairId).join(',')
  // biome-ignore lint/correctness/useExhaustiveDependencies: `reload` re-runs this on purpose
  useEffect(() => {
    if (!ctrl) return
    const ac = new AbortController()
    const wanted = compareKey ? compareKey.split(',') : []
    for (const id of ctrl.comparing) if (!wanted.includes(id)) ctrl.removeCompare(id)
    const releases = wanted.map((id, i) => {
      const color = COMPARE_COLORS[i % COMPARE_COLORS.length] as string
      fetchCandles(id, interval, { limit: PAGE, signal: ac.signal })
        .then(({ candles }) => ctrl.setCompare(id, candles.map(toBar), color))
        .catch(() => {})
      return stream.watch(id, interval)
    })
    const off = stream.on('candle', (e) => {
      if (e.interval === interval && wanted.includes(e.pairId)) {
        ctrl.upsertCompare(e.pairId, toBar(e.candle))
      }
    })
    return () => {
      ac.abort()
      off()
      for (const release of releases) release()
    }
  }, [ctrl, compareKey, interval, reload])

  // Data: history, older pages, live candles and resync after gaps.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `reload` re-runs this on purpose
  useEffect(() => {
    if (!ctrl) return
    const ac = new AbortController()
    const step = intervalSeconds(interval)
    let oldestMs: number | null = null
    let loadingOlder = false
    let exhausted = false
    setStatus({ loading: true, error: null })
    const { base, quote, exchange } = splitPair(pairId)
    const label = INTERVALS.find((i) => i.value === interval)?.label ?? interval
    ctrl.setWatermark([`${base}/${quote}`, `${label} · ${exchangeName(exchange as Exchange)}`])

    fetchCandles(pairId, interval, { limit: PAGE, signal: ac.signal })
      .then(({ candles }) => {
        ctrl.setData(candles.map(toBar), step)
        oldestMs = candles[0]?.open_time ?? null
        // Exchanges cap pages differently (OKX 100, Kraken 720), so a short
        // page does not mean the start of history. Only an empty one does.
        exhausted = candles.length === 0
        setStatus({ loading: false, error: null })
      })
      .catch((err: Error) => {
        if (!ac.signal.aborted) {
          const notFound = err instanceof ApiError && err.status === 404
          setStatus({ loading: false, error: err.message, notFound })
        }
      })

    ctrl.onNeedOlder(() => {
      if (loadingOlder || exhausted || oldestMs == null) return
      loadingOlder = true
      fetchCandles(pairId, interval, { limit: PAGE, end: oldestMs - 1, signal: ac.signal })
        .then(({ candles }) => {
          if (candles.length === 0) {
            exhausted = true
            return
          }
          ctrl.prepend(candles.map(toBar))
          oldestMs = candles[0]?.open_time ?? oldestMs
        })
        .catch(() => {
          // Leave it; scrolling again retries.
        })
        .finally(() => {
          loadingOlder = false
        })
    })

    const release = stream.watch(pairId, interval)
    const offCandle = stream.on('candle', (e) => {
      if (e.pairId === pairId && e.interval === interval) ctrl.upsert(toBar(e.candle))
    })
    const offResync = stream.on('resync', (e) => {
      if (e.pairId !== pairId || e.interval !== interval) return
      fetchCandles(pairId, interval, { limit: 200, signal: ac.signal })
        .then(({ candles }) => {
          for (const c of candles) ctrl.upsert(toBar(c))
        })
        .catch(() => {})
    })

    return () => {
      ac.abort()
      offCandle()
      offResync()
      release()
    }
  }, [ctrl, pairId, interval, reload])

  return { ctrl, status, interaction }
}
