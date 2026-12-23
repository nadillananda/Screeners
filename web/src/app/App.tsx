import { lazy, Suspense, useCallback, useEffect, useState } from 'react'
import { icons } from '../components/icons'
import { Logo } from '../components/Logo'
import { Menu } from '../components/Menu'
import ui from '../components/ui.module.css'
import { MarketStrip } from '../features/screener/MarketStrip'
import { ScreenerControls } from '../features/screener/ScreenerControls'
import { ScreenerTable } from '../features/screener/ScreenerTable'
import { useScreenerStore } from '../features/screener/store'
import { useScreenerStream } from '../features/screener/useScreenerStream'
import { fetchPresets, fetchScreen, type Preset } from '../lib/api'
import { navigate, useRoute } from '../lib/router'
import { load, save } from '../lib/storage'
import { stream } from '../lib/stream'
import { applyTheme, initialTheme, type ThemeChoice } from '../lib/theme'
import styles from './App.module.css'

// The chart pulls in the charting library; load it only when needed.
const ChartPage = lazy(() =>
  import('../features/chart/ChartPage').then((m) => ({ default: m.ChartPage })),
)

const PALETTE_KEY = 'screeners.palette'

export function App() {
  useEffect(() => stream.start(), [])
  useScreenerStream()
  const route = useRoute()
  const [presets, setPresets] = useState<Preset[]>([])
  const [toast, setToast] = useState<string | null>(null)
  const showToast = useCallback((text: string) => setToast(text), [])

  useEffect(() => {
    const ctrl = new AbortController()
    fetchPresets(ctrl.signal)
      .then(setPresets)
      .catch(() => {
        // The default screen still works without presets.
      })
    return () => ctrl.abort()
  }, [])

  // ?s=<slug> opens a shared screen.
  useEffect(() => {
    if (!route.shared) return
    const ctrl = new AbortController()
    fetchScreen(route.shared, ctrl.signal)
      .then((saved) => {
        useScreenerStore.getState().loadShared(saved.name, saved.screen)
        setToast(`Showing the shared screen “${saved.name}”.`)
      })
      .catch(() => setToast('That shared screen link is not valid.'))
    return () => ctrl.abort()
  }, [route.shared])

  useEffect(() => {
    if (!toast) return
    const timer = setTimeout(() => setToast(null), 4000)
    return () => clearTimeout(timer)
  }, [toast])

  return (
    <div className={styles.shell}>
      <header className={styles.top}>
        <a
          href="/"
          className={styles.brand}
          onClick={(e) => {
            e.preventDefault()
            navigate({})
          }}
        >
          <Logo height={26} />
        </a>
        <div className={styles.topRight}>
          <StatusPill />
          <PaletteToggle />
          <ThemeMenu />
        </div>
      </header>

      {route.chart ? (
        <main className={styles.main}>
          <Suspense fallback={<p className={styles.loading}>Loading chart…</p>}>
            <ChartPage key={route.chart} pairId={route.chart} tf={route.tf} />
          </Suspense>
        </main>
      ) : (
        <>
          <MarketStrip />
          <ScreenerControls presets={presets} onToast={showToast} />
          <main className={styles.main}>
            <ScreenerTable />
          </main>
          <footer className={styles.foot}>
            <span>Market data from public exchange APIs. Not financial advice.</span>
            <a href="https://github.com/nadillananda/Screeners" rel="noreferrer" target="_blank">
              Source on GitHub
            </a>
          </footer>
        </>
      )}

      <output className={styles.toast} data-open={toast != null} aria-live="polite">
        {toast}
      </output>
    </div>
  )
}

function StatusPill() {
  const status = useScreenerStore((s) => s.status)
  const total = useScreenerStore((s) => s.total)
  const shown = useScreenerStore((s) => s.rows.length)
  const error = useScreenerStore((s) => s.error)
  const label =
    status === 'live' ? 'Live' : status === 'connecting' ? 'Connecting' : 'Offline, retrying'

  return (
    <span
      className={styles.status}
      data-status={status}
      aria-live="polite"
      title={error ?? undefined}
    >
      <span className={styles.dot} aria-hidden="true" />
      {label}
      {status === 'live' && (
        <span className={styles.hideSmall}>
          {' '}
          · {shown} of {total} matches
        </span>
      )}
    </span>
  )
}

function PaletteToggle() {
  const [colorblind, setColorblind] = useState(() => load<string>(PALETTE_KEY, 'default') === 'cb')

  useEffect(() => {
    const root = document.documentElement
    if (colorblind) root.dataset.palette = 'cb'
    else delete root.dataset.palette
    save(PALETTE_KEY, colorblind ? 'cb' : 'default')
  }, [colorblind])

  return (
    <button
      type="button"
      className={`${ui.button} ${styles.hideSmall}`}
      aria-pressed={colorblind}
      title="Use blue and orange instead of green and red"
      onClick={() => setColorblind((v) => !v)}
    >
      Colorblind colors
    </button>
  )
}

const THEMES: { value: ThemeChoice; label: string; icon: keyof typeof icons }[] = [
  { value: 'system', label: 'Match system', icon: 'monitor' },
  { value: 'dark', label: 'Dark', icon: 'moon' },
  { value: 'light', label: 'Light', icon: 'sun' },
]

function ThemeMenu() {
  const [theme, setTheme] = useState<ThemeChoice>(initialTheme)
  useEffect(() => applyTheme(theme), [theme])
  const current = THEMES.find((t) => t.value === theme) ?? THEMES[0]

  return (
    <Menu
      label="Theme"
      align="right"
      trigger={(t) => (
        <button
          type="button"
          className={ui.iconButton}
          aria-label={`Theme: ${current?.label}`}
          title="Theme"
          {...t}
        >
          {icons[current?.icon ?? 'monitor']}
        </button>
      )}
    >
      {(close) =>
        THEMES.map((t) => (
          <button
            key={t.value}
            type="button"
            role="menuitemradio"
            aria-checked={theme === t.value}
            className={ui.menuItem}
            onClick={() => {
              setTheme(t.value)
              close()
            }}
          >
            {icons[t.icon]}
            {t.label}
          </button>
        ))
      }
    </Menu>
  )
}
