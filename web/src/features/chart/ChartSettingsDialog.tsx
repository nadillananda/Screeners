import { Dialog } from '../../components/Dialog'
import ui from '../../components/ui.module.css'
import styles from './Chart.module.css'
import { useChartStore } from './store'
import type { ChartSettings } from './types'

type Flag = 'grid' | 'countdown' | 'watermark' | 'priceLine'

const FLAGS: { key: Flag; label: string; hint: string }[] = [
  {
    key: 'priceLine',
    label: 'Last price line',
    hint: 'A dashed line and label at the latest price.',
  },
  {
    key: 'countdown',
    label: 'Time left in the bar',
    hint: 'A countdown under the last price until the current bar closes.',
  },
  { key: 'grid', label: 'Grid lines', hint: 'Faint lines behind the bars.' },
  {
    key: 'watermark',
    label: 'Symbol watermark',
    hint: 'The coin and timeframe in large faint letters behind the bars.',
  },
]

/** Display settings for every chart. Synced with the account like the rest. */
export function ChartSettingsDialog({ onClose }: { onClose: () => void }) {
  const settings = useChartStore((s) => s.settings)
  const setSettings = useChartStore((s) => s.setSettings)
  const choose = <K extends keyof ChartSettings>(key: K, value: ChartSettings[K]) =>
    setSettings({ [key]: value } as Partial<ChartSettings>)

  return (
    <Dialog title="Chart settings" onClose={onClose}>
      <div className={styles.settingsBody}>
        <fieldset className={styles.settingsGroup}>
          <legend>Times on the axis</legend>
          {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
          <div role="group" className={ui.segmented} aria-label="Time zone">
            <button
              type="button"
              aria-pressed={settings.timeZone === 'local'}
              onClick={() => choose('timeZone', 'local')}
            >
              My time zone
            </button>
            <button
              type="button"
              aria-pressed={settings.timeZone === 'utc'}
              onClick={() => choose('timeZone', 'utc')}
            >
              UTC
            </button>
          </div>
        </fieldset>
        <fieldset className={styles.settingsGroup}>
          <legend>Crosshair</legend>
          {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
          <div role="group" className={ui.segmented} aria-label="Crosshair">
            <button
              type="button"
              aria-pressed={settings.crosshair === 'normal'}
              onClick={() => choose('crosshair', 'normal')}
            >
              Free
            </button>
            <button
              type="button"
              aria-pressed={settings.crosshair === 'magnet'}
              onClick={() => choose('crosshair', 'magnet')}
            >
              Snap to close
            </button>
          </div>
        </fieldset>
        <fieldset className={styles.settingsGroup}>
          <legend>Show</legend>
          {FLAGS.map((f) => (
            <label key={f.key} className={styles.settingsCheck}>
              <input
                type="checkbox"
                checked={settings[f.key]}
                onChange={(e) => choose(f.key, e.target.checked)}
              />
              <span className={styles.settingsText}>
                {f.label}
                <small>{f.hint}</small>
              </span>
            </label>
          ))}
        </fieldset>
      </div>
    </Dialog>
  )
}
