import { useCallback, useEffect, useRef, useState } from 'react'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { formatPct, formatPrice, formatVolume } from '../../lib/format'
import type { Interval } from '../../lib/protocol/Interval'
import type { Row } from '../../lib/protocol/Row'
import { navigate } from '../../lib/router'
import { stream } from '../../lib/stream'
import { useScreenerStore } from '../screener/store'
import styles from './Chart.module.css'
import { ChartToolbar } from './ChartToolbar'
import { DrawingStyleBar, NoteEditor } from './DrawingStyleBar'
import { DrawingToolbar, TOOL_KEYS } from './DrawingToolbar'
import type { Drawing } from './drawings/model'
import type { Pt } from './drawings/shapes'
import { IndicatorsDialog } from './IndicatorsDialog'
import { Legend } from './Legend'
import { SymbolPanel } from './SymbolPanel'
import { useChartStore } from './store'
import { INTERVALS } from './types'
import { useChart } from './useChart'

interface Props {
  pairId: string
  tf: Interval | null
}

function splitPair(id: string): { base: string; quote: string; exchange: string } {
  const [exchange = '', rest = ''] = id.split(':')
  const [base = rest, quote = ''] = rest.split('-')
  return { base, quote, exchange }
}

export function ChartPage({ pairId, tf }: Props) {
  const box = useRef<HTMLDivElement>(null)
  const page = useRef<HTMLDivElement>(null)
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
    document.title = `${base}/${quote}${row ? ` ${formatPrice(row.price)}` : ''} · Screeners`
    return () => {
      document.title = 'Screeners'
    }
  }, [base, quote, row])

  const onEditText = useCallback((drawing: Drawing, at: Pt) => setNote({ drawing, at }), [])
  const { ctrl, status, interaction } = useChart(box, pairId, interval, onEditText, reload)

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
    if (document.fullscreenElement) void document.exitFullscreen()
    else void page.current?.requestFullscreen?.()
  }

  useEffect(() => {
    const onChange = () => setFullscreen(document.fullscreenElement != null)
    document.addEventListener('fullscreenchange', onChange)
    return () => document.removeEventListener('fullscreenchange', onChange)
  }, [])

  // Keyboard shortcuts, ignored while typing or with a dialog open.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null
      if (dialog || note || target?.closest('input, select, textarea, [role="dialog"]')) return
      const s = useChartStore.getState()
      const mod = e.metaKey || e.ctrlKey
      if (e.key === 'Escape') {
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
  }, [dialog, note, interaction])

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
              <dd className={styles.lastPrice}>{formatPrice(row.price)}</dd>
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
              <dt>RSI 14</dt>
              <dd>{row.rsi14 == null ? '–' : row.rsi14.toFixed(1)}</dd>
            </div>
            {row.stale && (
              <div>
                <dd className={styles.staleTag}>Feed paused</dd>
              </div>
            )}
          </dl>
        )}
      </header>

      <ChartToolbar
        onIndicators={() => setDialog({ focus: null })}
        onScreenshot={screenshot}
        onReset={() => ctrl?.resetView()}
        onFullscreen={toggleFullscreen}
        fullscreen={fullscreen}
        onTogglePanel={() => setPanelOpen((v) => !v)}
        panelOpen={panelOpen}
        onIntervalChange={changeInterval}
      />

      <DrawingToolbar onClearAll={clearAll} />

      <div className={styles.stage}>
        <div
          ref={box}
          className={styles.chartBox}
          aria-label={`${base}/${quote} ${intervalLabel} price chart`}
          role="img"
        />
        <Legend
          ctrl={ctrl}
          title={`${base}/${quote} · ${intervalLabel} · ${exchange}`}
          onEdit={(id) => setDialog({ focus: id })}
        />
        <DrawingStyleBar onEditText={(d) => setNote({ drawing: d, at: { x: 80, y: 80 } })} />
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
            {status.error ? (
              <>
                <p>Could not load the chart: {status.error}</p>
                <button type="button" className={ui.button} onClick={() => setReload((n) => n + 1)}>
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

      {panelOpen && <SymbolPanel current={pairId} onOpen={openSymbol} />}

      {dialog && <IndicatorsDialog focusId={dialog.focus} onClose={() => setDialog(null)} />}
    </div>
  )
}
