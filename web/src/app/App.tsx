import { lazy, Suspense, useEffect, useState } from 'react'
import { icons } from '../components/icons'
import { Logo } from '../components/Logo'
import { Menu } from '../components/Menu'
import ui from '../components/ui.module.css'
import { AccountButton } from '../features/account/AccountButton'
import { AccountDialogs } from '../features/account/AccountDialogs'
import { useAccountStore } from '../features/account/store'
import { startAccountSync } from '../features/account/sync'
import { AlertsButton } from '../features/alerts/AlertsButton'
import { startAlertFeed } from '../features/alerts/live'
import { ConnectionNotice } from '../features/screener/ConnectionNotice'
import { MarketStrip } from '../features/screener/MarketStrip'
import { ScreenerControls } from '../features/screener/ScreenerControls'
import { ScreenerTable } from '../features/screener/ScreenerTable'
import { useScreenerStore } from '../features/screener/store'
import { useScreenerStream } from '../features/screener/useScreenerStream'
import { fetchPresets, fetchScreen, type Preset } from '../lib/api'
import { hrefFor, navigate, useRoute, type View } from '../lib/router'
import { load, save } from '../lib/storage'
import { stream } from '../lib/stream'
import { applyTheme, initialTheme, type ThemeChoice } from '../lib/theme'
import { showToast, useToast } from '../lib/toast'
import type { LatencyStats } from '../workers/latency'
import styles from './App.module.css'

// The chart pulls in the charting library; load it only when needed.
const ChartPage = lazy(() =>
  import('../features/chart/ChartPage').then((m) => ({ default: m.ChartPage })),
)
const MarketHeatmap = lazy(() =>
  import('../features/market/MarketHeatmap').then((m) => ({ default: m.MarketHeatmap })),
)
const RsiMap = lazy(() => import('../features/market/RsiMap').then((m) => ({ default: m.RsiMap })))
const FuturesPage = lazy(() =>
  import('../features/futures/FuturesPage').then((m) => ({ default: m.FuturesPage })),
)

/** Pages in the header, besides charts. */
const PAGES: { view: View | null; label: string }[] = [
  { view: null, label: 'Screener' },
  { view: 'heatmap', label: 'Heatmap' },
  { view: 'rsi', label: 'RSI map' },
  { view: 'futures', label: 'Futures' },
]

const PALETTE_KEY = 'screeners.palette'

export function App() {
  useEffect(() => stream.start(), [])
  useEffect(() => {
    startAccountSync()
    startAlertFeed()
    void useAccountStore.getState().load()
  }, [])
  useScreenerStream()
  const route = useRoute()
  const [presets, setPresets] = useState<Preset[]>([])
  const toast = useToast((s) => s.text)
  const toastId = useToast((s) => s.id)
  const clearToast = useToast((s) => s.clear)

  useEffect(() => {
    const ctrl = new AbortController()
    fetchPresets(ctrl.signal)
      .then(setPresets)
      .catch(() => {
        // The default screen still works without presets.
      })
    return () => ctrl.abort()
  }, [])

  // Links from sign-in and address-check emails. The token leaves the
  // address bar at once so it is not kept in history or shared by accident.
  useEffect(() => {
    const params = new URLSearchParams(window.location.search)
    const signin = params.get('signin')
    const verify = params.get('verify')
    if (!signin && !verify) return
    params.delete('signin')
    params.delete('verify')
    const rest = params.toString()
    window.history.replaceState(null, '', rest ? `?${rest}` : window.location.pathname)
    const account = useAccountStore.getState()
    if (signin) {
      account
        .finishEmail({ token: signin })
        .then((me) => showToast(`Signed in as ${me.display_name}.`))
        .catch((err: Error) => showToast(err.message))
    }
    if (verify) {
      account
        .verifyEmail({ token: verify })
        .then(() => showToast('Email confirmed. You can sign in with it now.'))
        .catch((err: Error) =>
          showToast(
            err.message === 'please sign in'
              ? 'Sign in on this browser first, or type the code from the email in your account settings.'
              : err.message,
          ),
        )
    }
  }, [])

  // ?s=<slug> opens a shared screen.
  useEffect(() => {
    if (!route.shared) return
    const ctrl = new AbortController()
    fetchScreen(route.shared, ctrl.signal)
      .then((saved) => {
        useScreenerStore.getState().loadShared(saved.name, saved.screen, saved.layout)
        showToast(`Showing the shared screen “${saved.name}”.`)
      })
      .catch(() => showToast('That shared screen link is not valid.'))
    return () => ctrl.abort()
  }, [route.shared])

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new toast id restarts the timer on purpose
  useEffect(() => {
    if (!toast) return
    const timer = setTimeout(clearToast, 4500)
    return () => clearTimeout(timer)
  }, [toast, toastId, clearToast])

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
        <nav className={styles.nav} aria-label="Pages">
          {PAGES.map((p) => (
            <a
              key={p.label}
              href={hrefFor({ view: p.view })}
              aria-current={!route.chart && route.view === p.view ? 'page' : undefined}
              onClick={(e) => {
                e.preventDefault()
                navigate({ view: p.view })
              }}
            >
              {p.label}
            </a>
          ))}
        </nav>
        <div className={styles.topRight}>
          <StatusPill />
          <PaletteToggle />
          <ThemeMenu />
          <AlertsButton />
          <AccountButton />
        </div>
      </header>

      {route.chart ? (
        <main className={styles.main}>
          <Suspense fallback={<p className={styles.loading}>Loading chart…</p>}>
            <ChartPage key={route.chart} pairId={route.chart} tf={route.tf} />
          </Suspense>
        </main>
      ) : route.view ? (
        <main className={styles.main}>
          <Suspense fallback={<p className={styles.loading}>Loading…</p>}>
            {route.view === 'heatmap' ? (
              <MarketHeatmap />
            ) : route.view === 'futures' ? (
              <FuturesPage />
            ) : (
              <RsiMap />
            )}
          </Suspense>
        </main>
      ) : (
        <>
          <h1 className="visually-hidden">Crypto screener</h1>
          <MarketStrip />
          <ScreenerControls presets={presets} onToast={showToast} />
          <ConnectionNotice />
          <main className={styles.main}>
            <ScreenerTable />
          </main>
          <footer className={styles.foot}>
            <span>
              Market data from public exchange APIs. Market cap from{' '}
              <a href="https://www.coingecko.com" rel="noreferrer" target="_blank">
                CoinGecko
              </a>
              , Fear &amp; Greed from{' '}
              <a
                href="https://alternative.me/crypto/fear-and-greed-index/"
                rel="noreferrer"
                target="_blank"
              >
                alternative.me
              </a>
              . Not financial advice.
            </span>
            <a href="https://github.com/nadillananda/Screeners" rel="noreferrer" target="_blank">
              Source on GitHub
            </a>
          </footer>
        </>
      )}

      <AccountDialogs />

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
  const latency = useScreenerStore((s) => s.latency)
  const label =
    status === 'live' ? 'Live' : status === 'connecting' ? 'Connecting' : 'Offline, retrying'

  return (
    <span
      className={styles.status}
      data-status={status}
      aria-live="polite"
      title={error ?? (status === 'live' ? delayText(latency) : undefined)}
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

/** The status tooltip's line about delay from the exchange. */
function delayText(l: LatencyStats | null): string {
  if (!l) return 'Measuring the delay from the exchange…'
  const ms = (v: number) => (v < 1000 ? `${Math.round(v)} ms` : `${(v / 1000).toFixed(1)} s`)
  return `Delay from the exchange: ${ms(l.p50)} typical, ${ms(l.p95)} for the slowest 5% (last ${l.samples} updates)`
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
