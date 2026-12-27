import { useEffect, useRef } from 'react'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import styles from './Chart.module.css'

export const SPEEDS = [1, 2, 5, 10] as const
export type ReplaySpeed = (typeof SPEEDS)[number]

interface Props {
  /** Waiting for a click on the chart to pick the first bar. */
  picking: boolean
  playing: boolean
  speed: ReplaySpeed
  /** Time of the last bar shown, Unix seconds. */
  at: number | null
  onPlay: () => void
  onStep: (delta: number) => void
  onSpeed: (speed: ReplaySpeed) => void
  onExit: () => void
}

const fmt = new Intl.DateTimeFormat(undefined, {
  weekday: 'short',
  day: 'numeric',
  month: 'short',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
})

/** Controls under the chart while replaying past bars. */
export function ReplayBar(p: Props) {
  const exit = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (p.picking) exit.current?.focus()
  }, [p.picking])

  return (
    <div className={styles.replayBar} role="toolbar" aria-label="Replay controls">
      {p.picking ? (
        <span className={styles.replayHint}>
          Click the bar to start from. Bars after it are hidden until you play them.
        </span>
      ) : (
        <>
          <button
            type="button"
            className={ui.iconButton}
            aria-label="Back one bar"
            title="Back one bar (←)"
            onClick={() => p.onStep(-1)}
          >
            {icons.stepBack}
          </button>
          <button
            type="button"
            className={`${ui.iconButton} ${styles.replayPlay}`}
            aria-label={p.playing ? 'Pause' : 'Play'}
            title={p.playing ? 'Pause (Space)' : 'Play (Space)'}
            onClick={p.onPlay}
          >
            {p.playing ? icons.pause : icons.play}
          </button>
          <button
            type="button"
            className={ui.iconButton}
            aria-label="Forward one bar"
            title="Forward one bar (→)"
            onClick={() => p.onStep(1)}
          >
            {icons.stepForward}
          </button>
          {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
          <div role="group" className={ui.segmented} aria-label="Bars per second">
            {SPEEDS.map((s) => (
              <button
                key={s}
                type="button"
                aria-pressed={p.speed === s}
                title={`${s} bar${s === 1 ? '' : 's'} per second`}
                onClick={() => p.onSpeed(s)}
              >
                {s}×
              </button>
            ))}
          </div>
          {p.at != null && (
            <span className={styles.replayAt}>{fmt.format(new Date(p.at * 1000))}</span>
          )}
        </>
      )}
      <span className={styles.spacer} />
      <button ref={exit} type="button" className={ui.button} onClick={p.onExit}>
        {p.picking ? 'Cancel' : 'Back to live'}
      </button>
    </div>
  )
}
