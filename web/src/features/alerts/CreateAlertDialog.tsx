import { type FormEvent, useState } from 'react'
import { Dialog } from '../../components/Dialog'
import ui from '../../components/ui.module.css'
import type { Screen } from '../../lib/protocol/Screen'
import { showToast } from '../../lib/toast'
import { describeCondition } from '../screener/fields'
import { useScreenerStore } from '../screener/store'
import styles from './Alerts.module.css'
import { fromLocalInput, toLocalInput } from './endDate'
import { useAlertsStore } from './store'

/** Turns the screen on display into an alert. */
export function CreateAlertDialog({
  defaultName,
  onClose,
}: {
  defaultName: string
  onClose: () => void
}) {
  const base = useScreenerStore((s) => s.base)
  const view = useScreenerStore((s) => s.view)
  const watchlist = useScreenerStore((s) => s.watchlist)
  const create = useAlertsStore((s) => s.create)
  const [name, setName] = useState(defaultName)
  const [onEnter, setOnEnter] = useState(true)
  const [onLeave, setOnLeave] = useState(false)
  const [push, setPush] = useState(true)
  const [once, setOnce] = useState(false)
  const [endsAt, setEndsAt] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const watching = view === 'watchlist' && watchlist.length > 0
  const screen: Screen = { ...base, ids: watching ? watchlist : [], search: undefined }
  const filters = base.conditions.map(describeCondition)
  const usable = filters.length > 0 || watching

  const submit = async (e: FormEvent) => {
    e.preventDefault()
    setBusy(true)
    setError(null)
    try {
      await create({
        name: name.trim(),
        screen,
        onEnter,
        onLeave,
        push,
        once,
        endsAt: fromLocalInput(endsAt),
      })
      showToast(`Alert on “${name.trim()}” is on. The bell shows what it finds.`)
      onClose()
    } catch (err) {
      setError((err as Error).message)
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog title="Alert me about this screen" onClose={onClose}>
      {!usable ? (
        <p className={styles.what}>
          Add a filter first, for example “RSI 14 below 30”. An alert tells you when a coin starts
          or stops matching your filters, so it needs at least one. Alerts on your watchlist view
          work too.
        </p>
      ) : (
        <form className={styles.form} onSubmit={submit}>
          <p className={styles.what}>
            {filters.length > 0 ? filters.join(' · ') : 'Any change'}
            {base.quotes.length > 0 && ` · priced in ${base.quotes.join(', ')}`}
            {watching && ` · only your ${watchlist.length} watchlist coins`}
          </p>
          <label className={styles.label}>
            Name
            <input
              data-autofocus
              className={ui.input}
              value={name}
              maxLength={80}
              onChange={(e) => setName(e.target.value)}
            />
          </label>
          <fieldset className={styles.fieldset}>
            <legend>Tell me when a coin</legend>
            <label>
              <input
                type="checkbox"
                checked={onEnter}
                onChange={(e) => setOnEnter(e.target.checked)}
              />
              starts matching
            </label>
            <label>
              <input
                type="checkbox"
                checked={onLeave}
                onChange={(e) => setOnLeave(e.target.checked)}
              />
              stops matching
            </label>
          </fieldset>
          <fieldset className={styles.fieldset}>
            <legend>Fire</legend>
            <label>
              <input type="radio" name="fire" checked={!once} onChange={() => setOnce(false)} />
              every time (the same coin waits 15 minutes before it can fire again)
            </label>
            <label>
              <input type="radio" name="fire" checked={once} onChange={() => setOnce(true)} />
              once, then pause
            </label>
          </fieldset>
          <label className={styles.label}>
            End date (optional)
            <input
              type="datetime-local"
              className={ui.input}
              value={endsAt}
              min={toLocalInput(new Date().toISOString())}
              onChange={(e) => setEndsAt(e.target.value)}
            />
          </label>
          <label className={styles.check}>
            <input type="checkbox" checked={push} onChange={(e) => setPush(e.target.checked)} />
            Also push it to my browsers that have push on (turn it on from the bell)
          </label>
          <p className={styles.hint}>
            The screen is saved to your account and checked every few seconds. You can add a webhook
            or pause it later from the bell.
          </p>
          <div className={styles.inline}>
            <button
              type="submit"
              className={`${ui.button} ${ui.primary}`}
              disabled={busy || !name.trim() || (!onEnter && !onLeave)}
            >
              {busy ? 'Saving…' : 'Create alert'}
            </button>
            <button type="button" className={ui.button} onClick={onClose}>
              Cancel
            </button>
          </div>
          {error && (
            <p role="alert" className={styles.error}>
              {error}
            </p>
          )}
        </form>
      )}
    </Dialog>
  )
}
