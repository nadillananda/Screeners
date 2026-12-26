import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { formatPrice } from '../../lib/format'
import styles from './Chart.module.css'
import { type Drawing, toolInfo } from './drawings/model'
import { useChartStore } from './store'

const dateFmt = new Intl.DateTimeFormat(undefined, {
  day: 'numeric',
  month: 'short',
  hour: '2-digit',
  minute: '2-digit',
})

/** A short description: the price for levels, the start time for the rest. */
export function describeDrawing(d: Drawing): string {
  const first = d.anchors[0]
  if (!first) return ''
  if (['hline', 'hray', 'cross', 'pricelabel'].includes(d.kind)) return formatPrice(first.price)
  if (d.kind === 'text' && d.text) return `“${d.text}”`
  return dateFmt.format(new Date(first.time * 1000))
}

/** Every drawing on this coin, with show, lock and delete for each. */
export function ObjectList({ onClose }: { onClose: () => void }) {
  const drawings = useChartStore((s) => s.drawings)
  const selectedId = useChartStore((s) => s.selectedId)
  const select = useChartStore((s) => s.select)
  const updateDrawing = useChartStore((s) => s.updateDrawing)
  const removeDrawing = useChartStore((s) => s.removeDrawing)

  return (
    <section className={styles.objects} aria-label="Drawings on this coin">
      <header className={styles.objectsHead}>
        <h2>Drawings ({drawings.length})</h2>
        <button type="button" className={ui.iconButton} aria-label="Close" onClick={onClose}>
          {icons.close}
        </button>
      </header>
      {drawings.length === 0 ? (
        <p className={styles.objectsEmpty}>Nothing drawn on this coin yet.</p>
      ) : (
        <ul className={styles.objectsList}>
          {[...drawings].reverse().map((d) => {
            const info = toolInfo(d.kind)
            return (
              <li key={d.id} data-selected={d.id === selectedId} data-hidden={!!d.hidden}>
                <button
                  type="button"
                  className={styles.objectName}
                  onClick={() => select(d.id)}
                  aria-current={d.id === selectedId}
                >
                  <span className={styles.objectSwatch} style={{ background: d.color }} />
                  {icons[d.kind]}
                  <span className={styles.objectText}>
                    {info.label}
                    <small>{describeDrawing(d)}</small>
                  </span>
                </button>
                <button
                  type="button"
                  className={ui.iconButton}
                  aria-label={d.hidden ? `Show ${info.label}` : `Hide ${info.label}`}
                  aria-pressed={!!d.hidden}
                  onClick={() => updateDrawing({ ...d, hidden: !d.hidden })}
                >
                  {d.hidden ? icons.eyeOff : icons.eye}
                </button>
                <button
                  type="button"
                  className={ui.iconButton}
                  aria-label={d.locked ? `Unlock ${info.label}` : `Lock ${info.label}`}
                  aria-pressed={!!d.locked}
                  onClick={() => updateDrawing({ ...d, locked: !d.locked })}
                >
                  {d.locked ? icons.lock : icons.unlock}
                </button>
                <button
                  type="button"
                  className={ui.iconButton}
                  aria-label={`Delete ${info.label}`}
                  onClick={() => removeDrawing(d.id)}
                >
                  {icons.trash}
                </button>
              </li>
            )
          })}
        </ul>
      )}
    </section>
  )
}
