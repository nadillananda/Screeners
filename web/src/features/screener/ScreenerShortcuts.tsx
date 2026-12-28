import { Dialog } from '../../components/Dialog'
import styles from '../chart/Chart.module.css'

const KEYS: [string, string][] = [
  ['/', 'Search coins'],
  ['Esc', 'Clear the search'],
  ['↑ / ↓', 'Move between rows'],
  ['Enter', 'Open the chart of the focused row'],
  ['Alt ↑ / ↓', 'Move the focused column in the Columns menu'],
  ['?', 'Show this list'],
]

/** Keyboard shortcuts on the screener. */
export function ScreenerShortcuts({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title="Keyboard shortcuts" onClose={onClose}>
      <div className={styles.shortcuts}>
        <section>
          <h3>Screener</h3>
          <dl>
            {KEYS.map(([keys, what]) => (
              <div key={keys}>
                <dt>
                  <kbd className={styles.kbd}>{keys}</kbd>
                </dt>
                <dd>{what}</dd>
              </div>
            ))}
          </dl>
        </section>
      </div>
    </Dialog>
  )
}
