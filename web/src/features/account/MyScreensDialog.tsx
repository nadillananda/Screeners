import { useEffect, useState } from 'react'
import { Dialog } from '../../components/Dialog'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { account, type SavedScreen } from '../../lib/api'
import { timeAgo } from '../../lib/format'
import { navigate } from '../../lib/router'
import { showToast } from '../../lib/toast'
import { useAlertsStore } from '../alerts/store'
import { describeCondition } from '../screener/fields'
import styles from './Account.module.css'
import { useAccountStore } from './store'

const linkTo = (slug: string) => `${window.location.origin}${window.location.pathname}?s=${slug}`

function summary(screen: SavedScreen['screen']): string {
  const filters = screen.conditions.map(describeCondition)
  return filters.length > 0 ? filters.join(', ') : 'No filters'
}

export function MyScreensDialog() {
  const close = useAccountStore((s) => s.close)
  const alerts = useAlertsStore((s) => s.alerts)
  const loadAlerts = useAlertsStore((s) => s.load)
  const [screens, setScreens] = useState<SavedScreen[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [confirming, setConfirming] = useState<string | null>(null)
  const withAlert = new Set(alerts.map((a) => a.screen_slug))

  useEffect(() => {
    account
      .screens()
      .then(setScreens)
      .catch((err: Error) => setError(err.message))
  }, [])

  const remove = async (screen: SavedScreen) => {
    try {
      await account.removeScreen(screen.slug)
      setScreens((list) => list?.filter((s) => s.slug !== screen.slug) ?? null)
      setConfirming(null)
      // Its alert, if any, went with it.
      if (withAlert.has(screen.slug)) loadAlerts().catch(() => {})
      showToast(`Deleted “${screen.name}”.`)
    } catch (err) {
      setError((err as Error).message)
    }
  }

  const copy = async (screen: SavedScreen) => {
    try {
      await navigator.clipboard.writeText(linkTo(screen.slug))
      showToast('Link copied.')
    } catch {
      showToast(linkTo(screen.slug))
    }
  }

  return (
    <Dialog title="My screens" onClose={close}>
      <p className={styles.hint}>
        Screens you shared or set an alert on while signed in. Anyone with the link can open one.
      </p>
      {error && (
        <p role="alert" className={styles.error}>
          {error}
        </p>
      )}
      {screens == null ? (
        !error && <p className={styles.empty}>Loading…</p>
      ) : screens.length === 0 ? (
        <p className={styles.empty}>
          Nothing saved yet. Build a screen, then press Share or Alert.
        </p>
      ) : (
        <ul className={styles.list}>
          {screens.map((s) => (
            <li key={s.slug} className={styles.item}>
              <div className={styles.itemText}>
                <strong>
                  {s.name}
                  {withAlert.has(s.slug) && (
                    <span className={styles.tag}>
                      {icons.bell}
                      Alert
                    </span>
                  )}
                </strong>
                <span>
                  {summary(s.screen)} · saved {timeAgo(s.created_at)}
                </span>
              </div>
              {confirming === s.slug ? (
                <>
                  <button
                    type="button"
                    className={`${ui.button} ${styles.dangerButton}`}
                    onClick={() => remove(s)}
                  >
                    {withAlert.has(s.slug) ? 'Delete with its alert' : 'Delete'}
                  </button>
                  <button type="button" className={ui.button} onClick={() => setConfirming(null)}>
                    Keep
                  </button>
                </>
              ) : (
                <>
                  <button
                    type="button"
                    className={ui.button}
                    onClick={() => {
                      close()
                      navigate({ shared: s.slug })
                    }}
                  >
                    Open
                  </button>
                  <button
                    type="button"
                    className={ui.iconButton}
                    aria-label={`Copy link to ${s.name}`}
                    title="Copy link"
                    onClick={() => copy(s)}
                  >
                    {icons.copy}
                  </button>
                  <button
                    type="button"
                    className={ui.iconButton}
                    aria-label={`Delete ${s.name}`}
                    title="Delete"
                    onClick={() => setConfirming(s.slug)}
                  >
                    {icons.trash}
                  </button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  )
}
