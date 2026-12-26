import { useEffect, useMemo, useRef, useState } from 'react'
import { Dialog } from '../../components/Dialog'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { fetchCandles } from '../../lib/api'
import { exchangeName } from '../../lib/exchanges'
import { pairLabel, splitPair } from '../../lib/format'
import type { Exchange } from '../../lib/protocol/Exchange'
import type { Interval } from '../../lib/protocol/Interval'
import { load } from '../../lib/storage'
import { stream } from '../../lib/stream'
import { useThemeVersion } from '../../lib/theme'
import styles from './Chart.module.css'
import { ChartController } from './chartController'
import { readChartTheme } from './chartTheme'
import type { Drawing } from './drawings/model'
import { INDICATORS } from './indicators/registry'
import { useChartStore } from './store'
import { INTERVALS, intervalSeconds, toBar } from './types'

interface Props {
  index: number
  pairId: string
  interval: Interval
  /** The cell shows the main chart's coin, on its own timeframe. */
  followsMain: boolean
  /** Swap this cell with the main chart. */
  onOpen: () => void
  /** Lets the page move this chart's crosshair with the main one. */
  register: (index: number, ctrl: ChartController | null) => void
}

const HISTORY = 300

/**
 * A chart next to the main one: live candles, the same chart type and
 * price-pane indicators, and the coin's drawings (read only).
 */
export function MiniChart({ index, pairId, interval, followsMain, onOpen, register }: Props) {
  const box = useRef<HTMLDivElement>(null)
  const [ctrl, setCtrl] = useState<ChartController | null>(null)
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading')
  const [picking, setPicking] = useState(false)
  const setCell = useChartStore((s) => s.setCell)
  const themeVersion = useThemeVersion()
  const label = pairLabel(pairId)
  const intervalLabel = INTERVALS.find((i) => i.value === interval)?.label ?? interval

  useEffect(() => {
    const el = box.current
    if (!el) return
    const c = new ChartController(el, readChartTheme())
    setCtrl(c)
    register(index, c)
    return () => {
      register(index, null)
      c.destroy()
    }
  }, [index, register])

  // Look follows the main chart: type, scale, display settings and the
  // price-pane indicators (panes below would leave little room).
  useEffect(() => {
    if (!ctrl) return
    const apply = (
      s = useChartStore.getState(),
      prev?: ReturnType<typeof useChartStore.getState>,
    ) => {
      if (!prev || s.chartType !== prev.chartType) ctrl.setType(s.chartType)
      if (!prev || s.scaleMode !== prev.scaleMode) ctrl.setScaleMode(s.scaleMode)
      if (!prev || s.settings !== prev.settings) ctrl.setSettings(s.settings)
      if (!prev || s.indicators !== prev.indicators) {
        ctrl.setIndicators(
          s.indicators.filter((i) => {
            const def = INDICATORS[i.kind]
            return def.placement === 'overlay' && !def.custom
          }),
        )
      }
    }
    apply()
    return useChartStore.subscribe((s, prev) => apply(s, prev))
  }, [ctrl])

  useEffect(() => {
    if (ctrl && themeVersion > 0) ctrl.setTheme(readChartTheme())
  }, [ctrl, themeVersion])

  // The coin's drawings: live from the store when it is the main chart's
  // coin, otherwise as saved in this browser.
  useEffect(() => {
    if (!ctrl) return
    const show = () => {
      const s = useChartStore.getState()
      ctrl.layer.setDrawings(
        s.pairId === pairId ? s.drawings : load<Drawing[]>(`screeners.drawings.${pairId}`, []),
      )
    }
    show()
    return useChartStore.subscribe((s, prev) => {
      if (s.drawings !== prev.drawings || s.pairId !== prev.pairId) show()
    })
  }, [ctrl, pairId])

  useEffect(() => {
    if (!ctrl) return
    const ac = new AbortController()
    setStatus('loading')
    const { base, quote, exchange } = splitPair(pairId)
    ctrl.setWatermark([
      `${base}/${quote}`,
      `${intervalLabel} · ${exchangeName(exchange as Exchange)}`,
    ])
    fetchCandles(pairId, interval, { limit: HISTORY, signal: ac.signal })
      .then(({ candles }) => {
        ctrl.setData(candles.map(toBar), intervalSeconds(interval))
        setStatus('ready')
      })
      .catch(() => {
        if (!ac.signal.aborted) setStatus('error')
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
  }, [ctrl, pairId, interval, intervalLabel])

  return (
    <div className={styles.miniCell}>
      <header className={styles.miniHead}>
        <button
          type="button"
          className={styles.miniSymbol}
          title="Pick the coin for this chart"
          onClick={() => setPicking(true)}
        >
          <b>{label}</b>
          {followsMain && <small>same as main</small>}
          {icons.chevronDown}
        </button>
        <select
          className={styles.miniInterval}
          aria-label={`Timeframe of chart ${index + 2}`}
          value={interval}
          onChange={(e) => setCell(index, { interval: e.target.value as Interval })}
        >
          {INTERVALS.map((i) => (
            <option key={i.value} value={i.value}>
              {i.label}
            </option>
          ))}
        </select>
        <span className={styles.spacer} />
        <button
          type="button"
          className={ui.iconButton}
          aria-label={`Make ${label} ${intervalLabel} the main chart`}
          title="Make this the main chart"
          onClick={onOpen}
        >
          {icons.expand}
        </button>
      </header>
      <div className={styles.miniBody}>
        <div
          ref={box}
          className={styles.chartBox}
          role="img"
          aria-label={`${label} ${intervalLabel} chart`}
        />
        {status !== 'ready' && (
          <p className={styles.miniStatus}>
            {status === 'error' ? 'Could not load this chart.' : `Loading ${label}…`}
          </p>
        )}
      </div>
      {picking && (
        <PickPairDialog
          followsMain={followsMain}
          onPick={(id) => {
            setCell(index, { pairId: id })
            setPicking(false)
          }}
          onClose={() => setPicking(false)}
        />
      )}
    </div>
  )
}

interface SymbolInfo {
  id: string
  exchange: Exchange
  base: string
  quote: string
}

/** The coin for one chart cell: the main chart's, or any listed pair. */
function PickPairDialog({
  followsMain,
  onPick,
  onClose,
}: {
  followsMain: boolean
  onPick: (id: string | null) => void
  onClose: () => void
}) {
  const [query, setQuery] = useState('')
  const [all, setAll] = useState<SymbolInfo[]>([])

  useEffect(() => {
    const ac = new AbortController()
    fetch('/api/v1/symbols', { signal: ac.signal })
      .then((r) => (r.ok ? (r.json() as Promise<SymbolInfo[]>) : []))
      .then(setAll)
      .catch(() => {})
    return () => ac.abort()
  }, [])

  const q = query.trim().toUpperCase()
  const results = useMemo(
    () =>
      all.filter((s) => !q || s.base.includes(q) || `${s.base}${s.quote}`.includes(q)).slice(0, 40),
    [all, q],
  )

  return (
    <Dialog title="Coin for this chart" onClose={onClose}>
      <button
        type="button"
        className={ui.button}
        aria-pressed={followsMain}
        onClick={() => onPick(null)}
      >
        Same coin as the main chart
      </button>
      <label className={styles.searchField}>
        {icons.search}
        <span className="visually-hidden">Find a coin</span>
        <input
          data-autofocus
          className={ui.input}
          placeholder="Find a coin"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </label>
      <ul className={styles.panelList}>
        {results.map((s) => (
          <li key={s.id}>
            <button type="button" className={styles.panelRow} onClick={() => onPick(s.id)}>
              <span>
                <b>{s.base}</b>/{s.quote}
              </span>
              <span className={styles.panelExchange}>{exchangeName(s.exchange)}</span>
            </button>
          </li>
        ))}
        {results.length === 0 && <li className={styles.muted}>No match</li>}
      </ul>
    </Dialog>
  )
}
