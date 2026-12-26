import { useEffect, useMemo, useState } from 'react'
import { Dialog } from '../../components/Dialog'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { exchangeName } from '../../lib/exchanges'
import { pairLabel } from '../../lib/format'
import type { Exchange } from '../../lib/protocol/Exchange'
import styles from './Chart.module.css'
import { COMPARE_COLORS, MAX_COMPARES, useChartStore } from './store'

interface SymbolInfo {
  id: string
  exchange: Exchange
  base: string
  quote: string
}

/** Pick coins to draw over the chart, in percent, next to the main one. */
export function CompareDialog({ current, onClose }: { current: string; onClose: () => void }) {
  const compares = useChartStore((s) => s.compares)
  const addCompare = useChartStore((s) => s.addCompare)
  const removeCompare = useChartStore((s) => s.removeCompare)
  const [query, setQuery] = useState('')
  const [all, setAll] = useState<SymbolInfo[]>([])

  useEffect(() => {
    const ac = new AbortController()
    fetch('/api/v1/symbols', { signal: ac.signal })
      .then((r) => (r.ok ? (r.json() as Promise<SymbolInfo[]>) : []))
      .then(setAll)
      .catch(() => {})
    return () => ac.abort()
  }, [])

  const q = query.trim().toUpperCase()
  const results = useMemo(
    () =>
      all
        .filter((s) => s.id !== current && !compares.includes(s.id))
        .filter((s) => !q || s.base.includes(q) || `${s.base}${s.quote}`.includes(q))
        .slice(0, 40),
    [all, q, current, compares],
  )
  const full = compares.length >= MAX_COMPARES

  return (
    <Dialog title="Compare with another coin" onClose={onClose}>
      <p className={styles.compareHint}>
        Compared coins are drawn over the chart. The price scale switches to percent while they are
        shown, so every line starts from the same place. Up to {MAX_COMPARES}.
      </p>
      {compares.length > 0 && (
        <ul className={styles.compareList}>
          {compares.map((id, i) => (
            <li key={id}>
              <span
                className={styles.objectSwatch}
                style={{ background: COMPARE_COLORS[i % COMPARE_COLORS.length] }}
              />
              <span className={styles.toolName}>{pairLabel(id)}</span>
              <button
                type="button"
                className={ui.iconButton}
                aria-label={`Stop comparing ${pairLabel(id)}`}
                onClick={() => removeCompare(id)}
              >
                {icons.close}
              </button>
            </li>
          ))}
        </ul>
      )}
      <label className={styles.searchField}>
        {icons.search}
        <span className="visually-hidden">Find a coin to compare</span>
        <input
          data-autofocus
          className={ui.input}
          placeholder={full ? `Remove one to add another (up to ${MAX_COMPARES})` : 'Find a coin'}
          disabled={full}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </label>
      {!full && (
        <ul className={styles.panelList}>
          {results.map((s) => (
            <li key={s.id}>
              <button
                type="button"
                className={styles.panelRow}
                onClick={() => {
                  addCompare(s.id)
                  setQuery('')
                }}
              >
                <span>
                  <b>{s.base}</b>/{s.quote}
                </span>
                <span className={styles.panelExchange}>{exchangeName(s.exchange)}</span>
              </button>
            </li>
          ))}
          {results.length === 0 && <li className={styles.muted}>No match</li>}
        </ul>
      )}
    </Dialog>
  )
}
