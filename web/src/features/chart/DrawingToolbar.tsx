import { useEffect, useState } from 'react'
import { icons } from '../../components/icons'
import { Menu } from '../../components/Menu'
import ui from '../../components/ui.module.css'
import styles from './Chart.module.css'
import { TOOLS, type ToolInfo, type ToolKind } from './drawings/model'
import { useChartStore } from './store'

/** Keyboard shortcuts for the most used tools. */
export const TOOL_KEYS: Partial<Record<ToolKind, string>> = {
  trend: 't',
  arrow: 'a',
  hline: 'h',
  vline: 'v',
  channel: 'c',
  pitchfork: 'p',
  rect: 'r',
  fib: 'f',
  measure: 'm',
  avwap: 'w',
  text: 'n',
  pricelabel: 'l',
}

const GROUPS: { name: ToolInfo['group']; label: string }[] = [
  { name: 'Lines', label: 'Lines and channels' },
  { name: 'Shapes', label: 'Shapes' },
  { name: 'Measure', label: 'Fibonacci and measuring' },
  { name: 'Notes', label: 'Notes and labels' },
]

const keyHint = (kind: ToolKind) => {
  const key = TOOL_KEYS[kind]
  return key ? ` (${key.toUpperCase()})` : ''
}

/**
 * One group of tools: a button for the group's current tool, and a small
 * arrow that lists the whole group.
 */
function ToolGroup({ name, label }: { name: ToolInfo['group']; label: string }) {
  const tool = useChartStore((s) => s.tool)
  const setTool = useChartStore((s) => s.setTool)
  const tools = TOOLS.filter((t) => t.group === name)
  const active = tools.find((t) => t.kind === tool)
  const [last, setLast] = useState<ToolKind>(tools[0]?.kind ?? 'trend')
  useEffect(() => {
    if (active) setLast(active.kind)
  }, [active])
  const shown = active ?? tools.find((t) => t.kind === last) ?? (tools[0] as ToolInfo)

  return (
    <div className={styles.toolSplit}>
      <button
        type="button"
        className={ui.iconButton}
        aria-label={shown.label}
        title={`${shown.label}${keyHint(shown.kind)}: ${shown.hint}`}
        aria-pressed={!!active}
        onClick={() => setTool(tool === shown.kind ? 'cursor' : shown.kind)}
      >
        {icons[shown.kind]}
      </button>
      {tools.length > 1 && (
        <Menu
          label={label}
          align="side"
          trigger={(t) => (
            <button
              type="button"
              className={styles.toolCaret}
              aria-label={`All ${label.toLowerCase()}`}
              title={label}
              {...t}
            >
              <svg viewBox="0 0 6 6" width="6" height="6" aria-hidden="true">
                <path d="M0 6L6 6L6 0Z" fill="currentColor" />
              </svg>
            </button>
          )}
        >
          {(close) =>
            tools.map((t) => (
              <button
                key={t.kind}
                type="button"
                role="menuitemradio"
                aria-checked={tool === t.kind}
                className={ui.menuItem}
                title={t.hint}
                onClick={() => {
                  setTool(t.kind)
                  close()
                }}
              >
                {icons[t.kind]}
                <span className={styles.toolName}>{t.label}</span>
                {TOOL_KEYS[t.kind] && (
                  <kbd className={styles.kbd}>{TOOL_KEYS[t.kind]?.toUpperCase()}</kbd>
                )}
              </button>
            ))
          }
        </Menu>
      )}
    </div>
  )
}

export function DrawingToolbar({
  onClearAll,
  onToggleObjects,
  objectsOpen,
}: {
  onClearAll: () => void
  onToggleObjects: () => void
  objectsOpen: boolean
}) {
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
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" className={styles.toolGroup} aria-label="Tools">
        {GROUPS.map((g) => (
          <ToolGroup key={g.name} name={g.name} label={g.label} />
        ))}
      </div>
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
          aria-label="Drawings list"
          title="List every drawing on this coin"
          aria-pressed={objectsOpen}
          onClick={onToggleObjects}
        >
          {icons.list}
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
