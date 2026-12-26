import { icons } from '../../components/icons'
import { Menu } from '../../components/Menu'
import ui from '../../components/ui.module.css'
import type { Interval } from '../../lib/protocol/Interval'
import styles from './Chart.module.css'
import { useChartStore } from './store'
import { CHART_TYPES, INTERVALS, LAYOUTS, type ScaleMode } from './types'

interface Props {
  onIndicators: () => void
  onScreenshot: () => void
  onReset: () => void
  onFullscreen: () => void
  fullscreen: boolean
  onTogglePanel: () => void
  panelOpen: boolean
  onIntervalChange: (interval: Interval) => void
  onReplay: () => void
  replayOn: boolean
  onSettings: () => void
  onShortcuts: () => void
  onCompare: () => void
}

const SCALES: { value: ScaleMode; label: string; title: string }[] = [
  { value: 'normal', label: 'Linear', title: 'Linear price scale' },
  {
    value: 'log',
    label: 'Log',
    title: 'Logarithmic scale: equal moves in percent take equal space',
  },
  { value: 'percent', label: '%', title: 'Show change in percent from the first visible bar' },
  {
    value: 'indexed',
    label: '100',
    title: 'Indexed to 100: the first visible bar is 100, so moves read as points from there',
  },
]

export function ChartToolbar(p: Props) {
  const interval = useChartStore((s) => s.interval)
  const chartType = useChartStore((s) => s.chartType)
  const scaleMode = useChartStore((s) => s.scaleMode)
  const invertScale = useChartStore((s) => s.invertScale)
  const layout = useChartStore((s) => s.layout)
  const setLayout = useChartStore((s) => s.setLayout)
  const toggleInvert = useChartStore((s) => s.toggleInvert)
  const canUndo = useChartStore((s) => s.past.length > 0)
  const canRedo = useChartStore((s) => s.future.length > 0)
  const setChartType = useChartStore((s) => s.setChartType)
  const setScaleMode = useChartStore((s) => s.setScaleMode)
  const undo = useChartStore((s) => s.undo)
  const redo = useChartStore((s) => s.redo)
  const typeLabel = CHART_TYPES.find((t) => t.value === chartType)?.label ?? 'Candles'

  return (
    <div className={styles.toolbar} role="toolbar" aria-label="Chart controls">
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" className={ui.segmented} aria-label="Timeframe">
        {INTERVALS.map((i) => (
          <button
            key={i.value}
            type="button"
            aria-pressed={interval === i.value}
            onClick={() => p.onIntervalChange(i.value)}
          >
            {i.label}
          </button>
        ))}
      </div>

      <span className={styles.divider} aria-hidden="true" />

      <Menu
        label="Chart type"
        trigger={(t) => (
          <button type="button" className={ui.button} {...t} title="Chart type">
            {icons.candles}
            <span className={styles.hideSmall}>{typeLabel}</span>
            {icons.chevronDown}
          </button>
        )}
      >
        {(close) =>
          CHART_TYPES.map((t) => (
            <button
              key={t.value}
              type="button"
              role="menuitemradio"
              aria-checked={chartType === t.value}
              className={ui.menuItem}
              onClick={() => {
                setChartType(t.value)
                close()
              }}
            >
              {t.label}
            </button>
          ))
        }
      </Menu>

      <button type="button" className={ui.button} onClick={p.onIndicators}>
        {icons.indicators}
        <span>Indicators</span>
      </button>

      <button
        type="button"
        className={ui.button}
        title="Draw another coin over this chart, in percent"
        onClick={p.onCompare}
      >
        {icons.plus}
        <span className={styles.hideSmall}>Compare</span>
      </button>

      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" className={ui.segmented} aria-label="Price scale">
        {SCALES.map((s) => (
          <button
            key={s.value}
            type="button"
            title={s.title}
            aria-pressed={scaleMode === s.value}
            onClick={() => setScaleMode(s.value)}
          >
            {s.label}
          </button>
        ))}
      </div>

      <button
        type="button"
        className={`${ui.iconButton} ${styles.hideSmall}`}
        aria-label="Flip the price scale"
        title="Flip the price scale upside down"
        aria-pressed={invertScale}
        onClick={toggleInvert}
      >
        {icons.flip}
      </button>

      <Menu
        label="Layout"
        trigger={(t) => (
          <button
            type="button"
            className={`${ui.button} ${styles.hideSmall}`}
            title="Show several charts at once"
            {...t}
          >
            {icons.layout}
            <span>Layout</span>
          </button>
        )}
      >
        {(close) => (
          <>
            {LAYOUTS.map((l) => (
              <button
                key={l.value}
                type="button"
                role="menuitemradio"
                aria-checked={layout.mode === l.value}
                className={ui.menuItem}
                onClick={() => {
                  setLayout({ mode: l.value })
                  close()
                }}
              >
                {l.label}
              </button>
            ))}
            <button
              type="button"
              role="menuitemcheckbox"
              aria-checked={layout.syncCrosshair}
              className={ui.menuItem}
              onClick={() => setLayout({ syncCrosshair: !layout.syncCrosshair })}
            >
              {layout.syncCrosshair ? '✓ ' : ''}Move crosshairs together
            </button>
          </>
        )}
      </Menu>

      <button
        type="button"
        className={ui.button}
        aria-pressed={p.replayOn}
        title="Replay: pick a bar, then play the chart forward from there"
        onClick={p.onReplay}
      >
        {icons.replay}
        <span className={styles.hideSmall}>Replay</span>
      </button>

      <span className={styles.spacer} />

      <button
        type="button"
        className={ui.iconButton}
        aria-label="Undo"
        title="Undo (Ctrl+Z)"
        disabled={!canUndo}
        onClick={undo}
      >
        {icons.undo}
      </button>
      <button
        type="button"
        className={ui.iconButton}
        aria-label="Redo"
        title="Redo (Ctrl+Shift+Z)"
        disabled={!canRedo}
        onClick={redo}
      >
        {icons.redo}
      </button>
      <button
        type="button"
        className={ui.iconButton}
        aria-label="Chart settings"
        title="Chart settings"
        onClick={p.onSettings}
      >
        {icons.settings}
      </button>
      <button
        type="button"
        className={`${ui.iconButton} ${styles.hideSmall}`}
        aria-label="Keyboard shortcuts"
        title="Keyboard shortcuts (?)"
        onClick={p.onShortcuts}
      >
        {icons.keyboard}
      </button>
      <button
        type="button"
        className={ui.iconButton}
        aria-label="Reset view"
        title="Jump to the latest bar and fit prices"
        onClick={p.onReset}
      >
        {icons.reset}
      </button>
      <button
        type="button"
        className={ui.iconButton}
        aria-label="Save chart image"
        title="Save chart as PNG"
        onClick={p.onScreenshot}
      >
        {icons.camera}
      </button>
      <button
        type="button"
        className={ui.iconButton}
        aria-label={p.fullscreen ? 'Exit full screen' : 'Full screen'}
        title={p.fullscreen ? 'Exit full screen' : 'Full screen'}
        onClick={p.onFullscreen}
      >
        {p.fullscreen ? icons.shrink : icons.expand}
      </button>
      <button
        type="button"
        className={`${ui.iconButton} ${styles.hideSmall}`}
        aria-label="Coin list"
        title="Show or hide the coin list"
        aria-pressed={p.panelOpen}
        onClick={p.onTogglePanel}
      >
        {icons.panel}
      </button>
    </div>
  )
}
