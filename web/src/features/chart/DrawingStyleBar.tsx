import { useEffect, useRef, useState } from 'react'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import styles from './Chart.module.css'
import { DRAWING_COLORS, type Drawing, toolInfo } from './drawings/model'
import { useChartStore } from './store'

/** Tools whose single anchor is a price level an alert can watch. */
export const PRICE_LEVELS: ReadonlySet<string> = new Set(['hline', 'hray', 'cross', 'pricelabel'])

/** Floating controls for the selected drawing: color, width, lock, copy, alert, delete. */
export function DrawingStyleBar({
  onEditText,
  onClone,
  onAlert,
}: {
  onEditText: (d: Drawing) => void
  onClone: (d: Drawing) => void
  onAlert: (d: Drawing) => void
}) {
  const selected = useChartStore((s) => s.drawings.find((d) => d.id === s.selectedId))
  const setStyle = useChartStore((s) => s.setStyle)
  const updateDrawing = useChartStore((s) => s.updateDrawing)
  const removeDrawing = useChartStore((s) => s.removeDrawing)
  if (!selected) return null

  return (
    <div
      className={styles.styleBar}
      role="toolbar"
      aria-label={`${toolInfo(selected.kind).label} options`}
    >
      <span className={styles.styleName}>{toolInfo(selected.kind).label}</span>
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" className={styles.swatches} aria-label="Color">
        {DRAWING_COLORS.map((c) => (
          <button
            key={c}
            type="button"
            className={styles.swatchButton}
            style={{ background: c }}
            aria-label={`Color ${c}`}
            aria-pressed={selected.color === c}
            onClick={() => setStyle({ color: c })}
          />
        ))}
      </div>
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" className={ui.segmented} aria-label="Line width">
        {[1, 2, 3].map((w) => (
          <button
            key={w}
            type="button"
            aria-pressed={selected.width === w}
            onClick={() => setStyle({ width: w })}
          >
            {w}px
          </button>
        ))}
      </div>
      {selected.kind === 'text' && (
        <button type="button" className={ui.button} onClick={() => onEditText(selected)}>
          Edit text
        </button>
      )}
      {PRICE_LEVELS.has(selected.kind) && (
        <button
          type="button"
          className={ui.button}
          title="Get an alert when the price crosses this level"
          onClick={() => onAlert(selected)}
        >
          {icons.bell}
          <span className={styles.hideSmall}>Alert</span>
        </button>
      )}
      <button
        type="button"
        className={ui.iconButton}
        aria-label="Duplicate drawing"
        title="Duplicate (Ctrl+D)"
        onClick={() => onClone(selected)}
      >
        {icons.copy}
      </button>
      <button
        type="button"
        className={ui.iconButton}
        aria-label={selected.locked ? 'Unlock drawing' : 'Lock drawing'}
        aria-pressed={!!selected.locked}
        onClick={() => updateDrawing({ ...selected, locked: !selected.locked })}
      >
        {selected.locked ? icons.lock : icons.unlock}
      </button>
      <button
        type="button"
        className={ui.iconButton}
        aria-label="Delete drawing"
        title="Delete (Del)"
        onClick={() => removeDrawing(selected.id)}
      >
        {icons.trash}
      </button>
    </div>
  )
}

interface EditorProps {
  drawing: Drawing
  x: number
  y: number
  onDone: () => void
}

/** Small input placed where a note sits on the chart. */
export function NoteEditor({ drawing, x, y, onDone }: EditorProps) {
  const [text, setText] = useState(drawing.text ?? '')
  const input = useRef<HTMLInputElement>(null)
  const updateDrawing = useChartStore((s) => s.updateDrawing)
  const removeDrawing = useChartStore((s) => s.removeDrawing)

  useEffect(() => input.current?.focus(), [])

  const finish = (save: boolean) => {
    const value = text.trim()
    if (save && value) updateDrawing({ ...drawing, text: value })
    else if (!drawing.text) removeDrawing(drawing.id)
    onDone()
  }

  return (
    <input
      ref={input}
      className={styles.noteEditor}
      style={{ left: x, top: y }}
      aria-label="Note text"
      placeholder="Type a note, Enter to save"
      maxLength={120}
      value={text}
      onChange={(e) => setText(e.target.value)}
      onKeyDown={(e) => {
        e.stopPropagation()
        if (e.key === 'Enter') finish(true)
        if (e.key === 'Escape') finish(false)
      }}
      onBlur={() => finish(true)}
    />
  )
}
