import { type ReactNode, type RefObject, useLayoutEffect, useRef, useState } from 'react'
import { icons } from '../../components/icons'
import { Menu } from '../../components/Menu'
import ui from '../../components/ui.module.css'
import type { Interval } from '../../lib/protocol/Interval'
import styles from './Chart.module.css'
import { useChartStore } from './store'
import { CHART_TYPES, INTERVALS, LAYOUTS, type ScaleMode } from './types'

interface Props {
  /** The timeframe on screen, which a link can set without saving it. */
  interval: Interval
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

const SCALES: { value: ScaleMode; label: string; long: string; title: string }[] = [
  { value: 'normal', label: 'Linear', long: 'Linear scale', title: 'Linear price scale' },
  {
    value: 'log',
    label: 'Log',
    long: 'Log scale',
    title: 'Logarithmic scale: equal moves in percent take equal space',
  },
  {
    value: 'percent',
    label: '%',
    long: 'Percent scale',
    title: 'Show change in percent from the first visible bar',
  },
  {
    value: 'indexed',
    label: '100',
    long: 'Indexed to 100',
    title: 'Indexed to 100: the first visible bar is 100, so moves read as points from there',
  },
]

/**
 * How much of the toolbar fits on one row, from everything (0) to the phone
 * layout (3). Each step moves more into the "More" menu:
 * 1. settings, shortcuts, reset, image and full screen;
 * 2. labels shrink to icons and the scale flip moves;
 * 3. timeframes become a menu, and scales, layouts and replay move.
 * The widths are what each step needs in Chrome, with some room to spare.
 */
export type FitLevel = 0 | 1 | 2 | 3
export function fitLevel(width: number): FitLevel {
  if (width >= 1500) return 0
  if (width >= 1240) return 1
  if (width >= 820) return 2
  return 3
}

/** Width of an element, kept up to date. Starts from the window width. */
function useWidth(ref: RefObject<HTMLElement | null>): number {
  const [width, setWidth] = useState(() => window.innerWidth)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    setWidth(el.clientWidth)
    const ro = new ResizeObserver(([entry]) => {
      if (entry) setWidth(entry.contentRect.width)
    })
    ro.observe(el)
    return () => ro.disconnect()
  }, [ref])
  return width
}

export function ChartToolbar(p: Props) {
  const interval = p.interval
  const chartType = useChartStore((s) => s.chartType)
  const scaleMode = useChartStore((s) => s.scaleMode)
  const invertScale = useChartStore((s) => s.invertScale)
  const toggleInvert = useChartStore((s) => s.toggleInvert)
  const canUndo = useChartStore((s) => s.past.length > 0)
  const canRedo = useChartStore((s) => s.future.length > 0)
  const setChartType = useChartStore((s) => s.setChartType)
  const setScaleMode = useChartStore((s) => s.setScaleMode)
  const undo = useChartStore((s) => s.undo)
  const redo = useChartStore((s) => s.redo)
  const bar = useRef<HTMLDivElement>(null)
  const level = fitLevel(useWidth(bar))
  const typeLabel = CHART_TYPES.find((t) => t.value === chartType)?.label ?? 'Candles'
  const intervalLabel = INTERVALS.find((i) => i.value === interval)?.label ?? interval

  return (
    <div
      ref={bar}
      className={styles.toolbar}
      role="toolbar"
      aria-label="Chart controls"
      data-level={level}
    >
      {level < 3 ? (
        // biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA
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
      ) : (
        <Menu
          label="Timeframe"
          trigger={(t) => (
            <button
              type="button"
              className={ui.button}
              aria-label={`Timeframe: ${intervalLabel}`}
              {...t}
            >
              {intervalLabel}
              {icons.chevronDown}
            </button>
          )}
        >
          {(close) =>
            INTERVALS.map((i) => (
              <button
                key={i.value}
                type="button"
                role="menuitemradio"
                aria-checked={interval === i.value}
                className={ui.menuItem}
                onClick={() => {
                  p.onIntervalChange(i.value)
                  close()
                }}
              >
                {i.label}
              </button>
            ))
          }
        </Menu>
      )}

      <span className={styles.divider} aria-hidden="true" />

      <Menu
        label="Chart type"
        trigger={(t) => (
          <button
            type="button"
            className={ui.button}
            {...t}
            aria-label={`Chart type: ${typeLabel}`}
            title="Chart type"
          >
            {icons.candles}
            {level < 2 && <span>{typeLabel}</span>}
            {level < 3 && icons.chevronDown}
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

      <button
        type="button"
        className={ui.button}
        aria-label="Indicators"
        title="Add or change indicators"
        onClick={p.onIndicators}
      >
        {icons.indicators}
        {level < 3 && <span>Indicators</span>}
      </button>

      <button
        type="button"
        className={ui.button}
        aria-label="Compare"
        title="Draw another coin over this chart, in percent"
        onClick={p.onCompare}
      >
        {icons.plus}
        {level < 2 && <span>Compare</span>}
      </button>

      {level < 3 && (
        // biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA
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
      )}

      {level < 2 && (
        <button
          type="button"
          className={ui.iconButton}
          aria-label="Flip the price scale"
          title="Flip the price scale upside down"
          aria-pressed={invertScale}
          onClick={toggleInvert}
        >
          {icons.flip}
        </button>
      )}

      {level < 3 && (
        <Menu
          label="Layout"
          trigger={(t) => (
            <button
              type="button"
              className={ui.button}
              aria-label="Layout"
              title="Show several charts at once"
              {...t}
            >
              {icons.layout}
              {level < 2 && <span>Layout</span>}
            </button>
          )}
        >
          {(close) => <LayoutItems close={close} />}
        </Menu>
      )}

      {level < 3 && (
        <button
          type="button"
          className={ui.button}
          aria-label="Replay"
          aria-pressed={p.replayOn}
          title="Replay: pick a bar, then play the chart forward from there"
          onClick={p.onReplay}
        >
          {icons.replay}
          {level < 2 && <span>Replay</span>}
        </button>
      )}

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

      {level === 0 ? (
        <>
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
            className={ui.iconButton}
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
        </>
      ) : (
        <Menu
          label="More chart controls"
          align="right"
          trigger={(t) => (
            <button
              type="button"
              className={ui.iconButton}
              aria-label="More chart controls"
              title="More"
              {...t}
            >
              {icons.more}
            </button>
          )}
        >
          {(close) => (
            <>
              {level >= 3 && (
                <>
                  <p className={styles.menuHeading}>Price scale</p>
                  {SCALES.map((s) => (
                    <button
                      key={s.value}
                      type="button"
                      role="menuitemradio"
                      aria-checked={scaleMode === s.value}
                      className={ui.menuItem}
                      title={s.title}
                      onClick={() => {
                        setScaleMode(s.value)
                        close()
                      }}
                    >
                      {s.long}
                    </button>
                  ))}
                  <p className={styles.menuHeading}>Layout</p>
                  <LayoutItems close={close} />
                  <p className={styles.menuHeading}>More</p>
                  <button
                    type="button"
                    role="menuitemcheckbox"
                    aria-checked={p.replayOn}
                    className={ui.menuItem}
                    onClick={() => {
                      close()
                      p.onReplay()
                    }}
                  >
                    {icons.replay}
                    Replay
                  </button>
                </>
              )}
              {level >= 2 && (
                <button
                  type="button"
                  role="menuitemcheckbox"
                  aria-checked={invertScale}
                  className={ui.menuItem}
                  onClick={() => {
                    toggleInvert()
                    close()
                  }}
                >
                  {icons.flip}
                  Flip the price scale
                </button>
              )}
              <MoreItem
                icon={icons.settings}
                label="Chart settings"
                onClick={p.onSettings}
                close={close}
              />
              <MoreItem
                icon={icons.keyboard}
                label="Keyboard shortcuts"
                onClick={p.onShortcuts}
                close={close}
              />
              <MoreItem icon={icons.reset} label="Reset view" onClick={p.onReset} close={close} />
              <MoreItem
                icon={icons.camera}
                label="Save chart image"
                onClick={p.onScreenshot}
                close={close}
              />
              <MoreItem
                icon={p.fullscreen ? icons.shrink : icons.expand}
                label={p.fullscreen ? 'Exit full screen' : 'Full screen'}
                onClick={p.onFullscreen}
                close={close}
              />
            </>
          )}
        </Menu>
      )}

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

function MoreItem({
  icon,
  label,
  onClick,
  close,
}: {
  icon: ReactNode
  label: string
  onClick: () => void
  close: () => void
}) {
  return (
    <button
      type="button"
      role="menuitem"
      className={ui.menuItem}
      onClick={() => {
        close()
        onClick()
      }}
    >
      {icon}
      {label}
    </button>
  )
}

/** Layout choices, shared by the Layout menu and the phone "More" menu. */
function LayoutItems({ close }: { close: () => void }) {
  const layout = useChartStore((s) => s.layout)
  const setLayout = useChartStore((s) => s.setLayout)
  return (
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
  )
}
