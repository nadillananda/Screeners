import { useEffect, useMemo, useState } from 'react'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { exchangeName } from '../../lib/exchanges'
import { formatPct, formatPrice } from '../../lib/format'
import type { Exchange } from '../../lib/protocol/Exchange'
import { useScreenerStore } from '../screener/store'
import styles from './Chart.module.css'

interface SymbolInfo {
  id: string
  exchange: Exchange
  base: string
  quote: string
}

/** Coins from the current screen plus a search over every listed pair. */
export function SymbolPanel({
  current,
  onOpen,
}: {
  current: string
  onOpen: (id: string) => void
}) {
  const rows = useScreenerStore((s) => s.rows)
  const watchlist = useScreenerStore((s) => s.watchlist)
  const toggleWatch = useScreenerStore((s) => s.toggleWatch)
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
      q
        ? all.filter((s) => s.base.includes(q) || `${s.base}${s.quote}`.includes(q)).slice(0, 30)
        : [],
    [all, q],
  )

  return (
    <aside className={styles.panel} aria-label="Coins">
      <label className={styles.searchField}>
        {icons.search}
        <span className="visually-hidden">Find a coin</span>
        <input
          className={ui.input}
          placeholder="Find a coin"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </label>
      {q ? (
        <ul className={styles.panelList}>
          {results.map((s) => (
            <li key={s.id}>
              <button
                type="button"
                className={styles.panelRow}
                aria-current={s.id === current}
                onClick={() => onOpen(s.id)}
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
      ) : (
        <>
          <p className={styles.panelNote}>From your current screen</p>
          <ul className={styles.panelList}>
            {rows.map((r) => {
              const watched = watchlist.includes(r.id)
              return (
                <li key={r.id} className={styles.panelItem}>
                  <button
                    type="button"
                    className={styles.star}
                    data-on={watched}
                    aria-label={
                      watched ? `Remove ${r.base} from watchlist` : `Add ${r.base} to watchlist`
                    }
                    aria-pressed={watched}
                    onClick={() => toggleWatch(r.id)}
                  >
                    {watched ? icons.starFilled : icons.star}
                  </button>
                  <button
                    type="button"
                    className={styles.panelRow}
                    aria-current={r.id === current}
                    onClick={() => onOpen(r.id)}
                  >
                    <span>
                      <b>{r.base}</b>/{r.quote}
                    </span>
                    <span className={styles.panelNums}>
                      <span>{formatPrice(r.price)}</span>
                      <span className={r.change_24h_pct >= 0 ? styles.up : styles.down}>
                        {formatPct(r.change_24h_pct)}
                      </span>
                    </span>
                  </button>
                </li>
              )
            })}
          </ul>
        </>
      )}
    </aside>
  )
}
