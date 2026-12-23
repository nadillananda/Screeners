import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import styles from './Chart.module.css'
import { TOOLS, type ToolKind } from './drawings/model'
import { useChartStore } from './store'

/** Keyboard shortcuts for the most used tools. */
export const TOOL_KEYS: Partial<Record<ToolKind, string>> = {
  trend: 't',
  hline: 'h',
  rect: 'r',
  fib: 'f',
  measure: 'm',
  text: 'n',
}

const GROUP_ORDER = ['Lines', 'Shapes', 'Measure', 'Notes'] as const

export function DrawingToolbar({ onClearAll }: { onClearAll: () => void }) {
  const tool = useChartStore((s) => s.tool)
  const magnet = useChartStore((s) => s.magnet)
  const hidden = useChartStore((s) => s.hidden)
  const locked = useChartStore((s) => s.locked)
  const count = useChartStore((s) => s.drawings.length)
  const setTool = useChartStore((s) => s.setTool)
  const toggleMagnet = useChartStore((s) => s.toggleMagnet)
  const toggleHidden = useChartStore((s) => s.toggleHidden)
  const toggleLocked = useChartStore((s) => s.toggleLocked)

  return (
    <div
      className={styles.tools}
      role="toolbar"
      aria-label="Drawing tools"
      aria-orientation="vertical"
    >
      <button
        type="button"
        className={ui.iconButton}
        aria-label="Select and move"
        title="Select and move (Esc)"
        aria-pressed={tool === 'cursor'}
        onClick={() => setTool('cursor')}
      >
        {icons.cursor}
      </button>
      {GROUP_ORDER.map((group) => (
        // biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA
        <div role="group" key={group} className={styles.toolGroup} aria-label={group}>
          {TOOLS.filter((t) => t.group === group).map((t) => {
            const key = TOOL_KEYS[t.kind]
            return (
              <button
                key={t.kind}
                type="button"
                className={ui.iconButton}
                aria-label={t.label}
                title={`${t.label}${key ? ` (${key.toUpperCase()})` : ''}: ${t.hint}`}
                aria-pressed={tool === t.kind}
                onClick={() => setTool(tool === t.kind ? 'cursor' : t.kind)}
              >
                {icons[t.kind]}
              </button>
            )
          })}
        </div>
      ))}
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" className={styles.toolGroup} aria-label="Drawing options">
        <button
          type="button"
          className={ui.iconButton}
          aria-label="Magnet"
          title="Magnet: snap points to the nearest open, high, low or close"
          aria-pressed={magnet}
          onClick={toggleMagnet}
        >
          {icons.magnet}
        </button>
        <button
          type="button"
          className={ui.iconButton}
          aria-label={locked ? 'Unlock drawings' : 'Lock drawings'}
          title={locked ? 'Unlock all drawings' : 'Lock all drawings so they cannot be moved'}
          aria-pressed={locked}
          onClick={toggleLocked}
        >
          {locked ? icons.lock : icons.unlock}
        </button>
        <button
          type="button"
          className={ui.iconButton}
          aria-label={hidden ? 'Show drawings' : 'Hide drawings'}
          title={hidden ? 'Show drawings' : 'Hide drawings'}
          aria-pressed={hidden}
          onClick={toggleHidden}
        >
          {hidden ? icons.eyeOff : icons.eye}
        </button>
        <button
          type="button"
          className={ui.iconButton}
          aria-label="Remove all drawings"
          title="Remove all drawings on this coin"
          disabled={count === 0}
          onClick={onClearAll}
        >
          {icons.trash}
        </button>
      </div>
    </div>
  )
}
