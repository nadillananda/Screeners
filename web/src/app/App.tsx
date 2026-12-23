import { useEffect, useState } from 'react'
import { FilterBar } from '../features/screener/FilterBar'
import { ScreenerTable } from '../features/screener/ScreenerTable'
import { useScreenerStore } from '../features/screener/store'
import { useScreenerStream } from '../features/screener/useScreenerStream'
import { fetchPresets, type Preset } from '../lib/api'
import styles from './App.module.css'

const PALETTE_KEY = 'screeners.palette'

export function App() {
  useScreenerStream()
  const [presets, setPresets] = useState<Preset[]>([])

  useEffect(() => {
    const ctrl = new AbortController()
    fetchPresets(ctrl.signal)
      .then(setPresets)
      .catch(() => {
        // The default screen still works without presets.
      })
    return () => ctrl.abort()
  }, [])

  return (
    <div className={styles.shell}>
      <header className={styles.top}>
        <h1 className={styles.brand}>Screeners</h1>
        <div className={styles.topRight}>
          <PaletteToggle />
          <StatusPill />
        </div>
      </header>
      <FilterBar presets={presets} />
      <main className={styles.main}>
        <ScreenerTable />
      </main>
      <footer className={styles.foot}>
        <span>Market data from public exchange APIs. Not financial advice.</span>
        <a href="https://github.com/nadillananda/screeners" rel="noreferrer" target="_blank">
          Source on GitHub
        </a>
      </footer>
    </div>
  )
}

function StatusPill() {
  const status = useScreenerStore((s) => s.status)
  const total = useScreenerStore((s) => s.total)
  const shown = useScreenerStore((s) => s.rows.length)
  const error = useScreenerStore((s) => s.error)
  const label = status === 'live' ? 'Live' : status === 'connecting' ? 'Connecting' : 'Offline'

  return (
    <output className={styles.status} data-status={status} aria-live="polite">
      <span className={styles.dot} aria-hidden="true" />
      {label}
      {status === 'live' && ` · ${shown} of ${total} matches`}
      {error && <span className={styles.error}> · {error}</span>}
    </output>
  )
}

function readPalette(): boolean {
  try {
    return localStorage.getItem(PALETTE_KEY) === 'cb'
  } catch {
    return false
  }
}

function PaletteToggle() {
  const [colorblind, setColorblind] = useState(readPalette)

  useEffect(() => {
    const root = document.documentElement
    if (colorblind) root.dataset.palette = 'cb'
    else delete root.dataset.palette
    try {
      localStorage.setItem(PALETTE_KEY, colorblind ? 'cb' : 'default')
    } catch {
      // Storage can be blocked; the toggle still works for this visit.
    }
  }, [colorblind])

  return (
    <label className={styles.toggle}>
      <input
        type="checkbox"
        checked={colorblind}
        onChange={(e) => setColorblind(e.target.checked)}
      />
      Colorblind colors
    </label>
  )
}
