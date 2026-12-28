import { useCallback, useEffect, useRef, useState } from 'react'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { fetchCoin } from '../../lib/api'
import { exchangeName } from '../../lib/exchanges'
import { formatPct, formatPrice, formatUsd, formatVolume, splitPair } from '../../lib/format'
import type { CoinInfo } from '../../lib/protocol/CoinInfo'
import type { Exchange } from '../../lib/protocol/Exchange'
import type { Interval } from '../../lib/protocol/Interval'
import type { Row } from '../../lib/protocol/Row'
import type { Screen } from '../../lib/protocol/Screen'
import { navigate } from '../../lib/router'
import { stream } from '../../lib/stream'
import { showToast } from '../../lib/toast'
import { useAccountStore } from '../account/store'
import { useAlertsStore } from '../alerts/store'
import { useScreenerStore } from '../screener/store'
import styles from './Chart.module.css'
import { ChartSettingsDialog } from './ChartSettingsDialog'
import { ChartToolbar } from './ChartToolbar'
import { CompareDialog } from './CompareDialog'
import type { ChartController } from './chartController'
import { DrawingStyleBar, NoteEditor } from './DrawingStyleBar'
import { DrawingToolbar, TOOL_KEYS } from './DrawingToolbar'
import type { Drawing } from './drawings/model'
import type { Pt } from './drawings/shapes'
import { IndicatorsDialog } from './IndicatorsDialog'
import { Legend } from './Legend'
import { MiniChart } from './MiniChart'
import { ObjectList } from './ObjectList'
import { ReplayBar, type ReplaySpeed } from './ReplayBar'
import { ShortcutsDialog } from './ShortcutsDialog'
import { SidePanel } from './SidePanel'
import { useChartStore } from './store'
import { startChartSync } from './sync'
import { INTERVALS, intervalSeconds, LAYOUTS } from './types'
import { useChart } from './useChart'

interface Replay {
  picking: boolean
  playing: boolean
  speed: ReplaySpeed
  /** Time of the last bar shown. */
  at: number | null
}

interface Props {
  pairId: string
  tf: Interval | null
}

export function ChartPage({ pairId, tf }: Props) {
  const box = useRef<HTMLDivElement>(null)
  const page = useRef<HTMLDivElement>(null)
  const stage = useRef<HTMLDivElement>(null)
  const storedInterval = useChartStore((s) => s.interval)
  const interval = tf ?? storedInterval
  const openPair = useChartStore((s) => s.openPair)
  const setStoreInterval = useChartStore((s) => s.setInterval)
  const watchlist = useScreenerStore((s) => s.watchlist)
  const toggleWatch = useScreenerStore((s) => s.toggleWatch)
  const [row, setRow] = useState<Row | null>(
    () => useScreenerStore.getState().rows.find((r) => r.id === pairId) ?? null,
  )
  const [dialog, setDialog] = useState<{ focus: string | null } | null>(null)
  const [note, setNote] = useState<{ drawing: Drawing; at: Pt } | null>(null)
  const [panelOpen, setPanelOpen] = useState(true)
  const [objectsOpen, setObjectsOpen] = useState(false)
  const [settingsOpen, setSettingsOpen] = useState(false)
  const [shortcutsOpen, setShortcutsOpen] = useState(false)
  const [compareOpen, setCompareOpen] = useState(false)
  const [replay, setReplay] = useState<Replay | null>(null)
  const layout = useChartStore((s) => s.layout)
  const setCell = useChartStore((s) => s.setCell)
  const cellCount = LAYOUTS.find((l) => l.value === layout.mode)?.charts ?? 1
  const minis = useRef<(ChartController | null)[]>([])
  const registerMini = useCallback((i: number, c: ChartController | null) => {
    minis.current[i] = c
  }, [])

  // Settings and drawings follow the account while signed in.
  useEffect(() => startChartSync(), [])
  const [fullscreen, setFullscreen] = useState(false)
  const [reload, setReload] = useState(0)
  const { base, quote, exchange } = splitPair(pairId)

  useEffect(() => openPair(pairId), [openPair, pairId])

  useEffect(() => {
    setRow(useScreenerStore.getState().rows.find((r) => r.id === pairId) ?? null)
    return stream.on('pairRow', (e) => {
      if (e.row.id === pairId) setRow(e.row)
    })
  }, [pairId])

  useEffect(() => {
    document.title = `${base}/${quote}${row ? ` ${formatPrice(row.price, row.price_decimals)}` : ''} · Screeners`
    return () => {
      document.title = 'Screeners'
    }
  }, [base, quote, row])

  const onEditText = useCallback((drawing: Drawing, at: Pt) => setNote({ drawing, at }), [])
  const { ctrl, status, interaction } = useChart(box, pairId, interval, onEditText, reload)

  // Market cap and supply for the header; refreshed with the coin.
  const [coin, setCoin] = useState<CoinInfo | null>(null)
  useEffect(() => {
    const ac = new AbortController()
    setCoin(null)
    fetchCoin(base, ac.signal)
      .then((d) => setCoin(d.coin))
      .catch(() => {})
    return () => ac.abort()
  }, [base])

  // The other charts' crosshairs follow the main chart's.
  useEffect(() => {
    if (!ctrl) return
    ctrl.onCrosshairTime(
      layout.syncCrosshair && cellCount > 1
        ? (time) => {
            for (const m of minis.current) m?.showCrosshairAt(time)
          }
        : null,
    )
    return () => ctrl.onCrosshairTime(null)
  }, [ctrl, layout.syncCrosshair, cellCount])

  /** Swaps a cell with the main chart. */
  const openCell = (i: number) => {
    const cell = layout.cells[i]
    if (!cell) return
    setCell(i, { pairId: cell.pairId == null ? null : pairId, interval })
    setStoreInterval(cell.interval)
    navigate({ chart: cell.pairId ?? pairId, tf: cell.interval })
  }

  // A new coin or timeframe reloads the data, which ends any replay.
  // biome-ignore lint/correctness/useExhaustiveDependencies: reset when the chart's data changes
  useEffect(() => setReplay(null), [pairId, interval, reload])

  // Picking the replay start: the next press on the chart chooses the bar.
  useEffect(() => {
    const el = stage.current
    if (!replay?.picking || !ctrl || !el) return
    const onDown = (e: PointerEvent) => {
      const rect = box.current?.getBoundingClientRect()
      if (!rect || e.button !== 0) return
      const x = e.clientX - rect.left
      if (
        x < 0 ||
        x > ctrl.chart.paneSize(0).width ||
        e.clientY - rect.top > ctrl.chart.paneSize(0).height
      )
        return
      e.stopPropagation()
      e.preventDefault()
      const index = ctrl.indexAt(x)
      if (index == null) return
      ctrl.startReplay(index)
      setReplay((r) => r && { ...r, picking: false, at: ctrl.replayBar?.time ?? null })
    }
    el.addEventListener('pointerdown', onDown, true)
    return () => el.removeEventListener('pointerdown', onDown, true)
  }, [replay?.picking, ctrl])

  const stepReplay = useCallback(
    (delta: number): boolean => {
      if (!ctrl) return false
      const more = ctrl.stepReplay(delta)
      setReplay((r) => r && { ...r, at: ctrl.replayBar?.time ?? r.at })
      return more
    },
    [ctrl],
  )

  // Playing: one bar per tick until the newest bar.
  useEffect(() => {
    if (!replay?.playing || replay.picking) return
    const timer = setInterval(() => {
      if (!stepReplay(1)) setReplay((r) => r && { ...r, playing: false })
    }, 1000 / replay.speed)
    return () => clearInterval(timer)
  }, [replay?.playing, replay?.picking, replay?.speed, stepReplay])

  const toggleReplay = useCallback(() => {
    if (replay) {
      ctrl?.stopReplay()
      setReplay(null)
    } else {
      useChartStore.getState().setTool('cursor')
      setReplay({ picking: true, playing: false, speed: 1, at: null })
    }
  }, [replay, ctrl])

  const cloneDrawing = useCallback(
    (d: Drawing) => useChartStore.getState().cloneDrawing(d.id, intervalSeconds(interval)),
    [interval],
  )

  /** An alert for when the price crosses a level drawn on the chart. */
  const alertAtLevel = async (d: Drawing) => {
    const level = d.anchors[0]?.price
    if (level == null) return
    const account = useAccountStore.getState()
    if (account.status !== 'signedIn') {
      account.open('signIn', 'Sign in to get an alert when the price gets there.')
      return
    }
    const price = row?.price ?? ctrl?.data[ctrl.data.length - 1]?.close
    const above = price == null || level > price
    const name = `${base}/${quote} ${above ? 'above' : 'below'} ${formatPrice(level, row?.price_decimals)}`
    const screen: Screen = {
      conditions: [{ field: 'price', rule: { op: above ? 'gt' : 'lt', value: level } }],
      quotes: [],
      ids: [pairId],
      exchanges: [],
      sort: { field: 'price', dir: 'desc' },
      limit: 10,
      hide_stables: false,
      group_by_coin: false,
      columns: [],
    }
    try {
      // A price level is usually a one-off, so it pauses after firing.
      await useAlertsStore
        .getState()
        .create({ name, screen, onEnter: true, onLeave: false, once: true })
      showToast(
        `Alert set: ${name}. It fires once, then pauses; change that in the bell. It also pushes if push is on.`,
      )
    } catch (err) {
      showToast((err as Error).message)
    }
  }

  const changeInterval = (next: Interval) => {
    setStoreInterval(next)
    navigate({ chart: pairId, tf: next }, { replace: true })
  }

  const openSymbol = (id: string) => navigate({ chart: id, tf: interval })

  const screenshot = () => {
    if (!ctrl) return
    ctrl.screenshot().toBlob((blob) => {
      if (!blob) return
      const url = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = url
      a.download = `${base}${quote}-${interval}-${new Date().toISOString().slice(0, 16).replace(':', '')}.png`
      a.click()
      setTimeout(() => URL.revokeObjectURL(url), 1000)
    })
  }

  const toggleFullscreen = () => {
    const done = document.fullscreenElement
      ? document.exitFullscreen()
      : page.current?.requestFullscreen?.()
    // iPhones have no full screen API, and other browsers can refuse.
    if (!done) showToast('Full screen is not available here.')
    else done.catch(() => showToast('Full screen is not available here.'))
  }

  useEffect(() => ctrl?.setPriceDecimals(row?.price_decimals ?? null), [ctrl, row?.price_decimals])

  useEffect(() => {
    const onChange = () => setFullscreen(document.fullscreenElement != null)
    document.addEventListener('fullscreenchange', onChange)
    return () => document.removeEventListener('fullscreenchange', onChange)
  }, [])

  // Keyboard shortcuts, ignored while typing or with a dialog open.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null
      if (
        dialog ||
        note ||
        compareOpen ||
        target?.closest('input, select, textarea, [role="dialog"]')
      ) {
        return
      }
      const s = useChartStore.getState()
      const mod = e.metaKey || e.ctrlKey
      if (e.key === '?') {
        setShortcutsOpen(true)
        return
      }
      if (e.key === 'R' && e.shiftKey && !mod) {
        e.preventDefault()
        toggleReplay()
        return
      }
      if (replay && !replay.picking && !mod) {
        if (e.key === ' ') {
          e.preventDefault()
          setReplay((r) => r && { ...r, playing: !r.playing })
          return
        }
        if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
          e.preventDefault()
          stepReplay(e.key === 'ArrowRight' ? 1 : -1)
          return
        }
      }
      if (mod && e.key.toLowerCase() === 'd' && s.selectedId) {
        e.preventDefault()
        const d = s.drawings.find((x) => x.id === s.selectedId)
        if (d) cloneDrawing(d)
        return
      }
      if (e.key === 'Escape') {
        if (replay?.picking) {
          setReplay(null)
          return
        }
        if (interaction.current?.cancel()) return
        if (s.tool !== 'cursor') s.setTool('cursor')
        else s.select(null)
      } else if ((e.key === 'Delete' || e.key === 'Backspace') && s.selectedId) {
        e.preventDefault()
        s.removeDrawing(s.selectedId)
      } else if (mod && e.key.toLowerCase() === 'z') {
        e.preventDefault()
        if (e.shiftKey) s.redo()
        else s.undo()
      } else if (mod && e.key.toLowerCase() === 'y') {
        e.preventDefault()
        s.redo()
      } else if (!mod && !e.altKey) {
        const kind = (Object.keys(TOOL_KEYS) as (keyof typeof TOOL_KEYS)[]).find(
          (k) => TOOL_KEYS[k] === e.key.toLowerCase(),
        )
        if (kind) s.setTool(s.tool === kind ? 'cursor' : kind)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [dialog, note, compareOpen, interaction, replay, toggleReplay, stepReplay, cloneDrawing])

  const clearAll = () => {
    const s = useChartStore.getState()
    if (s.drawings.length > 0) s.clearDrawings()
  }

  const watched = watchlist.includes(pairId)
  const up = (row?.change_24h_pct ?? 0) >= 0
  const intervalLabel = INTERVALS.find((i) => i.value === interval)?.label ?? interval

  return (
    <div ref={page} className={styles.page} data-panel={panelOpen}>
      <header className={styles.head}>
        <button
          type="button"
          className={ui.iconButton}
          aria-label="Back to the screener"
          title="Back to the screener"
          onClick={() => navigate({})}
        >
          {icons.back}
        </button>
        <button
          type="button"
          className={styles.star}
          data-on={watched}
          aria-label={watched ? 'Remove from watchlist' : 'Add to watchlist'}
          aria-pressed={watched}
          onClick={() => toggleWatch(pairId)}
        >
          {watched ? icons.starFilled : icons.star}
        </button>
        <h1 className={styles.symbol}>
          {base}
          <span>/{quote}</span>
        </h1>
        <span className={styles.exchange}>{exchange}</span>
        {row && (
          <dl className={styles.stats}>
            <div>
              <dt className="visually-hidden">Last price</dt>
              <dd className={styles.lastPrice}>{formatPrice(row.price, row.price_decimals)}</dd>
            </div>
            <div>
              <dt>24h</dt>
              <dd className={up ? styles.up : styles.down}>{formatPct(row.change_24h_pct)}</dd>
            </div>
            <div className={styles.hideSmall}>
              <dt>Volume</dt>
              <dd>{formatVolume(row.quote_volume_24h)}</dd>
            </div>
            <div className={styles.hideSmall}>
              <dt>RSI 1h</dt>
              <dd>{row.rsi14 == null ? '–' : row.rsi14.toFixed(1)}</dd>
            </div>
            {coin && (
              <>
                <div className={styles.hideSmall} title="Market cap and rank from CoinGecko">
                  <dt>Market cap</dt>
                  <dd>
                    {formatUsd(coin.market_cap)} <span className={styles.muted}>#{coin.rank}</span>
                  </dd>
                </div>
                {coin.circulating_supply != null && (
                  <div
                    className={styles.hideSmall}
                    title={
                      coin.max_supply != null
                        ? `Circulating supply out of a maximum of ${formatVolume(coin.max_supply)}`
                        : 'Circulating supply'
                    }
                  >
                    <dt>Supply</dt>
                    <dd>
                      {formatVolume(coin.circulating_supply)}
                      {coin.max_supply != null && (
                        <span className={styles.muted}> / {formatVolume(coin.max_supply)}</span>
                      )}
                    </dd>
                  </div>
                )}
              </>
            )}
            {row.stale && (
              <div>
                <dd className={styles.staleTag}>Feed paused</dd>
              </div>
            )}
          </dl>
        )}
      </header>

      <ChartToolbar
        interval={interval}
        onIndicators={() => setDialog({ focus: null })}
        onScreenshot={screenshot}
        onReset={() => ctrl?.resetView()}
        onFullscreen={toggleFullscreen}
        fullscreen={fullscreen}
        onTogglePanel={() => setPanelOpen((v) => !v)}
        panelOpen={panelOpen}
        onIntervalChange={changeInterval}
        onReplay={toggleReplay}
        replayOn={replay != null}
        onSettings={() => setSettingsOpen(true)}
        onShortcuts={() => setShortcutsOpen(true)}
        onCompare={() => setCompareOpen(true)}
      />

      <DrawingToolbar
        onClearAll={clearAll}
        onToggleObjects={() => setObjectsOpen((v) => !v)}
        objectsOpen={objectsOpen}
      />

      <div className={styles.stage} data-layout={layout.mode}>
        <div ref={stage} className={styles.mainCell} data-picking={replay?.picking ?? false}>
          <div
            ref={box}
            className={styles.chartBox}
            aria-label={`${base}/${quote} ${intervalLabel} price chart`}
            role="img"
          />
          <Legend
            ctrl={ctrl}
            decimals={row?.price_decimals ?? null}
            title={`${base}/${quote} · ${intervalLabel} · ${exchange}`}
            onEdit={(id) => setDialog({ focus: id })}
          />
          <DrawingStyleBar
            onEditText={(d) => setNote({ drawing: d, at: { x: 80, y: 80 } })}
            onClone={cloneDrawing}
            onAlert={(d) => void alertAtLevel(d)}
          />
          {objectsOpen && <ObjectList onClose={() => setObjectsOpen(false)} />}
          {replay && (
            <ReplayBar
              picking={replay.picking}
              playing={replay.playing}
              speed={replay.speed}
              at={replay.at}
              onPlay={() => setReplay((r) => r && { ...r, playing: !r.playing })}
              onStep={(delta) => {
                setReplay((r) => r && { ...r, playing: false })
                stepReplay(delta)
              }}
              onSpeed={(speed) => setReplay((r) => r && { ...r, speed })}
              onExit={toggleReplay}
            />
          )}
          {note && (
            <NoteEditor
              drawing={note.drawing}
              x={note.at.x}
              y={note.at.y}
              onDone={() => setNote(null)}
            />
          )}
          {(status.loading || status.error) && (
            <div className={styles.overlay} role="status">
              {status.notFound ? (
                <>
                  <p>
                    {base}/{quote} is not listed on {exchangeName(exchange as Exchange)}.
                  </p>
                  <p className={styles.overlayHint}>
                    Pick another coin from the list, or go back to the screener.
                  </p>
                  <button type="button" className={ui.button} onClick={() => navigate({})}>
                    Back to the screener
                  </button>
                </>
              ) : status.error ? (
                <>
                  <p>Could not load the chart: {status.error}</p>
                  <button
                    type="button"
                    className={ui.button}
                    onClick={() => setReload((n) => n + 1)}
                  >
                    Try again
                  </button>
                </>
              ) : (
                <p>
                  Loading {base}/{quote}…
                </p>
              )}
            </div>
          )}
        </div>
        {layout.cells.slice(0, cellCount - 1).map((cell, i) => (
          <MiniChart
            // biome-ignore lint/suspicious/noArrayIndexKey: cells are positions in the layout
            key={i}
            index={i}
            pairId={cell.pairId ?? pairId}
            interval={cell.interval}
            followsMain={cell.pairId == null}
            onOpen={() => openCell(i)}
            register={registerMini}
          />
        ))}
      </div>

      {panelOpen && (
        <SidePanel pairId={pairId} decimals={row?.price_decimals ?? null} onOpen={openSymbol} />
      )}

      {dialog && <IndicatorsDialog focusId={dialog.focus} onClose={() => setDialog(null)} />}
      {settingsOpen && <ChartSettingsDialog onClose={() => setSettingsOpen(false)} />}
      {shortcutsOpen && <ShortcutsDialog onClose={() => setShortcutsOpen(false)} />}
      {compareOpen && <CompareDialog current={pairId} onClose={() => setCompareOpen(false)} />}
    </div>
  )
}
