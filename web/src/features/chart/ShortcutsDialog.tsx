import { Dialog } from '../../components/Dialog'
import styles from './Chart.module.css'
import { TOOL_KEYS } from './DrawingToolbar'
import { TOOLS } from './drawings/model'

const isMac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform)
const mod = isMac ? '⌘' : 'Ctrl'

const GENERAL: [string, string][] = [
  ['Esc', 'Cancel the drawing in progress, or deselect'],
  ['Delete', 'Remove the selected drawing'],
  [`${mod} Z`, 'Undo'],
  [`${mod} Shift Z`, 'Redo'],
  [`${mod} D`, 'Duplicate the selected drawing'],
  ['Shift R', 'Start or stop a replay'],
  ['Space', 'Play or pause the replay'],
  ['→ / ←', 'Step the replay one bar'],
  ['?', 'Show this list'],
]

/** Every keyboard shortcut on the chart. */
export function ShortcutsDialog({ onClose }: { onClose: () => void }) {
  const tools = TOOLS.filter((t) => TOOL_KEYS[t.kind])
  return (
    <Dialog title="Keyboard shortcuts" onClose={onClose}>
      <div className={styles.shortcuts}>
        <section>
          <h3>Chart</h3>
          <dl>
            {GENERAL.map(([keys, what]) => (
              <div key={keys}>
                <dt>
                  <kbd className={styles.kbd}>{keys}</kbd>
                </dt>
                <dd>{what}</dd>
              </div>
            ))}
          </dl>
        </section>
        <section>
          <h3>Drawing tools</h3>
          <dl>
            {tools.map((t) => (
              <div key={t.kind}>
                <dt>
                  <kbd className={styles.kbd}>{TOOL_KEYS[t.kind]?.toUpperCase()}</kbd>
                </dt>
                <dd>{t.label}</dd>
              </div>
            ))}
          </dl>
          <p className={styles.shortcutsNote}>Press a tool's key again to put it down.</p>
        </section>
      </div>
    </Dialog>
  )
}
