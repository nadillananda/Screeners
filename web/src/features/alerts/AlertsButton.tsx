import { type FormEvent, useEffect, useState } from 'react'
import { Dialog } from '../../components/Dialog'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { type AlertEventInfo, type AlertInfo, pushApi } from '../../lib/api'
import { formatPrice, timeAgo } from '../../lib/format'
import { currentBlocker, disablePush, enablePush } from '../../lib/push'
import { navigate } from '../../lib/router'
import { showToast } from '../../lib/toast'
import { useAccountStore } from '../account/store'
import styles from './Alerts.module.css'
import { fromLocalInput, pausedLabel, toLocalInput } from './endDate'
import { desktopSupported } from './live'
import { describeEvent, useAlertsStore } from './store'

/** The bell in the header. Only there when signed in. */
export function AlertsButton() {
  const signedIn = useAccountStore((s) => s.status === 'signedIn')
  const unread = useAlertsStore((s) => s.unread)
  const open = useAlertsStore((s) => s.panelOpen)
  const openPanel = useAlertsStore((s) => s.openPanel)
  const closePanel = useAlertsStore((s) => s.closePanel)
  if (!signedIn) return null
  return (
    <>
      <button
        type="button"
        className={`${ui.iconButton} ${styles.bell}`}
        aria-label={unread > 0 ? `Alerts, ${unread} new` : 'Alerts'}
        title="Alerts"
        onClick={openPanel}
      >
        {icons.bell}
        {unread > 0 && (
          <span className={styles.badge} aria-hidden="true">
            {unread > 99 ? '99+' : unread}
          </span>
        )}
      </button>
      {open && <AlertsPanel onClose={closePanel} />}
    </>
  )
}

function AlertsPanel({ onClose }: { onClose: () => void }) {
  const events = useAlertsStore((s) => s.events)
  const alerts = useAlertsStore((s) => s.alerts)
  const loaded = useAlertsStore((s) => s.loaded)
  const load = useAlertsStore((s) => s.load)
  const [tab, setTab] = useState<'recent' | 'manage'>('recent')

  // Alerts may have been added or fired on another device meanwhile.
  useEffect(() => {
    load().catch(() => {})
  }, [load])

  const go = (route: { chart?: string; shared?: string }) => {
    onClose()
    navigate(route)
  }

  return (
    <Dialog title="Alerts" onClose={onClose}>
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" aria-label="Show" className={`${ui.segmented} ${styles.tabs}`}>
        <button type="button" aria-pressed={tab === 'recent'} onClick={() => setTab('recent')}>
          Recent
        </button>
        <button type="button" aria-pressed={tab === 'manage'} onClick={() => setTab('manage')}>
          Your alerts{alerts.length > 0 ? ` (${alerts.length})` : ''}
        </button>
      </div>

      {tab === 'recent' ? (
        <>
          <NotifySettings />
          {!loaded ? (
            <p className={styles.empty}>Loading…</p>
          ) : events.length === 0 ? (
            <p className={styles.empty}>
              Nothing yet.{' '}
              {alerts.length === 0
                ? 'Build a screen with a filter, then press Alert to get told when coins start or stop matching it.'
                : 'You will see coins here as they start or stop matching your alert screens.'}
            </p>
          ) : (
            <ul className={styles.list}>
              {events.map((e) => (
                <EventItem key={e.id} event={e} onChart={() => go({ chart: e.pair_id })} />
              ))}
            </ul>
          )}
        </>
      ) : alerts.length === 0 ? (
        <p className={styles.empty}>
          No alerts yet. Build a screen with at least one filter, then press Alert next to Share.
        </p>
      ) : (
        <ul className={styles.list}>
          {alerts.map((a) => (
            <AlertCard key={a.id} alert={a} onOpen={() => go({ shared: a.screen_slug })} />
          ))}
        </ul>
      )}

      <p className={styles.foot}>
        Screens are checked every few seconds. A coin is reported at most once every 15 minutes per
        alert, so one hovering at a filter's edge does not flood you. Up to 20 alerts.
      </p>
    </Dialog>
  )
}

function EventItem({ event, onChart }: { event: AlertEventInfo; onChart: () => void }) {
  return (
    <li className={styles.event} data-kind={event.kind}>
      <span className={styles.kind} aria-hidden="true">
        {event.kind === 'enter' ? '↗' : '↘'}
      </span>
      <div className={styles.text}>
        <strong>{describeEvent(event)}</strong>
        <span>
          at {formatPrice(event.price)} · {timeAgo(event.created_at)}
        </span>
      </div>
      <button type="button" className={ui.button} onClick={onChart}>
        Chart
      </button>
    </li>
  )
}

/**
 * Web Push when the browser and server support it, so alerts arrive with
 * Screeners closed. Otherwise notifications from an open tab only.
 */
function NotifySettings() {
  const userId = useAccountStore((s) => s.me?.id ?? null)
  const push = useAlertsStore((s) => s.push)
  const setPush = useAlertsStore((s) => s.setPush)
  const [server, setServer] = useState<boolean | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const blocker = currentBlocker()

  useEffect(() => {
    // Push needs the server's database; without it there is no key.
    pushApi
      .key()
      .then(() => setServer(true))
      .catch(() => setServer(false))
  }, [])

  if (blocker === 'unsupported' || server === false) return <DesktopToggle />
  if (blocker === 'insecure') {
    return (
      <div className={styles.desktop}>
        <span className={styles.hint}>
          Notifications need the site on https (or localhost). Ask whoever runs this server to set
          PUBLIC_URL to an https address.
        </span>
      </div>
    )
  }

  const run = async (job: () => Promise<void>) => {
    setBusy(true)
    setError(null)
    try {
      await job()
    } catch (err) {
      setError((err as Error).message)
    } finally {
      setBusy(false)
    }
  }
  const turnOn = () =>
    run(async () => {
      if (!userId) return
      await enablePush(userId)
      setPush('on')
      showToast('Push is on in this browser. Alerts arrive even with Screeners closed.')
    })
  const turnOff = () =>
    run(async () => {
      await disablePush()
      setPush('off')
    })
  const test = () =>
    run(async () => {
      const { sent, failed } = await pushApi.test()
      showToast(
        sent > 0
          ? `Test sent to ${sent} ${sent === 1 ? 'browser' : 'browsers'}${failed ? `, ${failed} failed` : ''}.`
          : 'No browser got the test. Turn push on first.',
      )
    })

  return (
    <div className={styles.desktop}>
      <span>Push notifications in this browser, even with Screeners closed</span>
      {blocker === 'denied' ? (
        <span className={styles.hint}>Blocked in this browser's site settings</span>
      ) : push === 'on' ? (
        <span className={styles.inline}>
          <button type="button" className={ui.button} disabled={busy} onClick={test}>
            Send a test
          </button>
          <button
            type="button"
            className={ui.button}
            aria-pressed="true"
            title="Turn push off in this browser"
            disabled={busy}
            onClick={turnOff}
          >
            On
          </button>
        </span>
      ) : (
        <button
          type="button"
          className={ui.button}
          disabled={busy || push === 'unknown' || server == null}
          onClick={turnOn}
        >
          {busy ? 'Turning on…' : 'Turn on'}
        </button>
      )}
      {error && (
        <p role="alert" className={styles.error}>
          {error}
        </p>
      )}
    </div>
  )
}

function DesktopToggle() {
  const desktop = useAlertsStore((s) => s.desktop)
  const setDesktop = useAlertsStore((s) => s.setDesktop)
  const [permission, setPermission] = useState<NotificationPermission>(() =>
    desktopSupported() ? Notification.permission : 'denied',
  )
  if (!desktopSupported()) return null
  const on = desktop && permission === 'granted'

  const toggle = async () => {
    if (on) {
      setDesktop(false)
      return
    }
    const result = permission === 'granted' ? permission : await Notification.requestPermission()
    setPermission(result)
    setDesktop(result === 'granted')
  }

  return (
    <div className={styles.desktop}>
      <span>Desktop notifications while this tab is in the background</span>
      {permission === 'denied' ? (
        <span className={styles.hint}>Blocked in this browser's site settings</span>
      ) : (
        <button type="button" className={ui.button} aria-pressed={on} onClick={toggle}>
          {on ? 'On' : 'Turn on'}
        </button>
      )}
    </div>
  )
}

function AlertCard({ alert, onOpen }: { alert: AlertInfo; onOpen: () => void }) {
  const update = useAlertsStore((s) => s.update)
  const remove = useAlertsStore((s) => s.remove)
  const [hook, setHook] = useState(alert.webhook_url ?? '')
  const [error, setError] = useState<string | null>(null)
  const [confirm, setConfirm] = useState(false)

  const run = async (fn: () => Promise<void>, done?: string) => {
    setError(null)
    try {
      await fn()
      if (done) showToast(done)
    } catch (err) {
      setError((err as Error).message)
    }
  }

  const saveHook = (e: FormEvent) => {
    e.preventDefault()
    const url = hook.trim()
    void run(
      () => update(alert.id, { webhook_url: url || null }),
      url ? 'Webhook saved.' : 'Webhook removed.',
    )
  }

  const copySecret = async () => {
    try {
      await navigator.clipboard.writeText(alert.webhook_secret ?? '')
      showToast('Secret copied.')
    } catch {
      showToast('Could not copy. Select the secret and copy it by hand.')
    }
  }

  return (
    <li className={styles.card} data-paused={!alert.active}>
      <div className={styles.cardHead}>
        <strong>{alert.screen_name}</strong>
        {!alert.active && <span className={styles.tag}>{pausedLabel(alert.paused_reason)}</span>}
        <span className={styles.spacer} />
        <button
          type="button"
          className={ui.button}
          onClick={() => run(() => update(alert.id, { active: !alert.active }))}
        >
          {alert.active ? 'Pause' : 'Resume'}
        </button>
      </div>

      <div className={styles.checks}>
        <label>
          <input
            type="checkbox"
            checked={alert.on_enter}
            onChange={(e) => run(() => update(alert.id, { on_enter: e.target.checked }))}
          />
          When a coin starts matching
        </label>
        <label>
          <input
            type="checkbox"
            checked={alert.on_leave}
            onChange={(e) => run(() => update(alert.id, { on_leave: e.target.checked }))}
          />
          When a coin stops matching
        </label>
        <label>
          <input
            type="checkbox"
            checked={alert.push}
            onChange={(e) => run(() => update(alert.id, { push: e.target.checked }))}
          />
          Push to my browsers with push on
        </label>
      </div>

      <div className={styles.options}>
        <label>
          Fire{' '}
          <select
            className={ui.input}
            value={alert.once ? 'once' : 'every'}
            onChange={(e) => run(() => update(alert.id, { once: e.target.value === 'once' }))}
          >
            <option value="every">every time</option>
            <option value="once">once, then pause</option>
          </select>
        </label>
        <label>
          Ends{' '}
          <input
            type="datetime-local"
            className={ui.input}
            defaultValue={toLocalInput(alert.ends_at)}
            key={alert.ends_at ?? 'none'}
            onBlur={(e) => {
              const next = fromLocalInput(e.target.value)
              if (next !== alert.ends_at) void run(() => update(alert.id, { ends_at: next }))
            }}
          />
        </label>
        {alert.ends_at && (
          <button
            type="button"
            className={ui.button}
            onClick={() => run(() => update(alert.id, { ends_at: null }), 'End date removed.')}
          >
            No end date
          </button>
        )}
      </div>

      <details className={styles.webhook} open={alert.webhook_url != null}>
        <summary>Webhook {alert.webhook_url ? '(on)' : '(optional)'}</summary>
        <div className={styles.webhookBody}>
          <p className={styles.hint}>
            Each batch of events is sent as JSON in a POST to this https address. The
            X-Screeners-Signature header holds an HMAC-SHA256 of the timestamp and body, made with
            the secret below.
          </p>
          <form className={styles.inline} onSubmit={saveHook}>
            <input
              className={ui.input}
              type="url"
              inputMode="url"
              aria-label="Webhook address"
              placeholder="https://example.com/hooks/screeners"
              maxLength={500}
              value={hook}
              onChange={(e) => setHook(e.target.value)}
            />
            <button type="submit" className={ui.button}>
              Save
            </button>
            {alert.webhook_url && (
              <button
                type="button"
                className={ui.button}
                onClick={() => {
                  setHook('')
                  void run(() => update(alert.id, { webhook_url: null }), 'Webhook removed.')
                }}
              >
                Remove
              </button>
            )}
          </form>
          {alert.webhook_secret && (
            <p className={styles.secret}>
              Secret <code>{alert.webhook_secret}</code>
              <button type="button" className={styles.linkButton} onClick={copySecret}>
                Copy
              </button>
            </p>
          )}
          {alert.webhook_paused ? (
            <p className={styles.error}>
              Paused after 10 failed deliveries
              {alert.webhook_error ? ` (${alert.webhook_error})` : ''}. Save the address again to
              resume.
            </p>
          ) : (
            alert.webhook_error && (
              <p className={styles.hint}>Last delivery failed: {alert.webhook_error}</p>
            )
          )}
        </div>
      </details>

      <div className={styles.cardFoot}>
        <button type="button" className={styles.linkButton} onClick={onOpen}>
          Open screen
        </button>
        <span className={styles.spacer} />
        {confirm ? (
          <>
            <button
              type="button"
              className={`${styles.linkButton} ${styles.danger}`}
              onClick={() => run(() => remove(alert.id), 'Alert deleted.')}
            >
              Delete this alert
            </button>
            <button type="button" className={styles.linkButton} onClick={() => setConfirm(false)}>
              Keep
            </button>
          </>
        ) : (
          <button type="button" className={styles.linkButton} onClick={() => setConfirm(true)}>
            Delete
          </button>
        )}
      </div>

      {error && (
        <p role="alert" className={styles.error}>
          {error}
        </p>
      )}
    </li>
  )
}
