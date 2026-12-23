import { useId, useMemo, useState } from 'react'
import { Dialog } from '../../components/Dialog'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import styles from './Chart.module.css'
import { INDICATOR_LIST, INDICATORS, type IndicatorInstance } from './indicators/registry'
import { useChartStore } from './store'

const GROUPS = ['Trend', 'Momentum', 'Volatility', 'Volume'] as const

export function IndicatorsDialog({
  focusId,
  onClose,
}: {
  focusId: string | null
  onClose: () => void
}) {
  const [query, setQuery] = useState('')
  const indicators = useChartStore((s) => s.indicators)
  const addIndicator = useChartStore((s) => s.addIndicator)
  const q = query.trim().toLowerCase()
  const matches = useMemo(
    () =>
      INDICATOR_LIST.filter(
        (d) => !q || d.name.toLowerCase().includes(q) || d.description.toLowerCase().includes(q),
      ),
    [q],
  )

  return (
    <Dialog title="Indicators" onClose={onClose}>
      {indicators.length > 0 && (
        <section className={styles.dialogSection} aria-label="On this chart">
          <h3>On this chart</h3>
          {indicators.map((inst) => (
            <ActiveIndicator key={inst.id} inst={inst} open={inst.id === focusId} />
          ))}
        </section>
      )}
      <section className={styles.dialogSection} aria-label="Add an indicator">
        <h3>Add</h3>
        <label className={styles.searchField}>
          {icons.search}
          <span className="visually-hidden">Search indicators</span>
          <input
            className={ui.input}
            placeholder="Search, e.g. RSI or bands"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
        {GROUPS.map((group) => {
          const list = matches.filter((d) => d.group === group)
          if (list.length === 0) return null
          return (
            <div key={group} className={styles.catalogGroup}>
              <h4>{group}</h4>
              <ul className={styles.catalog}>
                {list.map((d) => (
                  <li key={d.kind}>
                    <button
                      type="button"
                      className={styles.catalogItem}
                      onClick={() => addIndicator(d.kind)}
                    >
                      <span>
                        <strong>{d.name}</strong>
                        <small>{d.description}</small>
                      </span>
                      <span className={styles.addTag}>{icons.plus} Add</span>
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          )
        })}
        {matches.length === 0 && <p className={styles.muted}>No indicator matches “{query}”.</p>}
      </section>
    </Dialog>
  )
}

function ActiveIndicator({ inst, open }: { inst: IndicatorInstance; open: boolean }) {
  const def = INDICATORS[inst.kind]
  const uid = useId()
  const updateIndicator = useChartStore((s) => s.updateIndicator)
  const removeIndicator = useChartStore((s) => s.removeIndicator)
  const [draft, setDraft] = useState<Record<string, string>>(() =>
    Object.fromEntries(def.params.map((p) => [p.key, String(inst.params[p.key] ?? p.default)])),
  )

  const commit = (key: string, raw: string) => {
    const value = Number.parseFloat(raw)
    if (!Number.isFinite(value)) return
    updateIndicator(inst.id, { params: { ...inst.params, [key]: value } })
  }

  return (
    <details className={styles.active} open={open || undefined}>
      <summary>
        <span className={styles.swatch} style={{ background: inst.color }} aria-hidden="true" />
        <span className={styles.activeName}>{def.label(inst.params)}</span>
        <button
          type="button"
          className={ui.iconButton}
          aria-label={`${inst.visible ? 'Hide' : 'Show'} ${def.name}`}
          onClick={(e) => {
            e.preventDefault()
            updateIndicator(inst.id, { visible: !inst.visible })
          }}
        >
          {inst.visible ? icons.eye : icons.eyeOff}
        </button>
        <button
          type="button"
          className={ui.iconButton}
          aria-label={`Remove ${def.name}`}
          onClick={(e) => {
            e.preventDefault()
            removeIndicator(inst.id)
          }}
        >
          {icons.trash}
        </button>
      </summary>
      {def.params.length > 0 ? (
        <div className={styles.params}>
          {def.params.map((p) => (
            <div key={p.key} className={styles.param}>
              <label htmlFor={`${uid}-${p.key}`}>{p.label}</label>
              {p.options ? (
                <select
                  id={`${uid}-${p.key}`}
                  className={ui.input}
                  value={inst.params[p.key] ?? p.default}
                  onChange={(e) => commit(p.key, e.target.value)}
                >
                  {p.options.map((label, i) => (
                    <option key={label} value={i}>
                      {label}
                    </option>
                  ))}
                </select>
              ) : (
                <input
                  id={`${uid}-${p.key}`}
                  className={ui.input}
                  type="number"
                  inputMode="decimal"
                  min={p.min}
                  max={p.max}
                  step={p.step}
                  value={draft[p.key] ?? ''}
                  onChange={(e) => setDraft({ ...draft, [p.key]: e.target.value })}
                  onBlur={(e) => commit(p.key, e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') commit(p.key, e.currentTarget.value)
                  }}
                />
              )}
            </div>
          ))}
          <p className={styles.muted}>{def.description}</p>
        </div>
      ) : (
        <p className={styles.muted}>{def.description}</p>
      )}
    </details>
  )
}
