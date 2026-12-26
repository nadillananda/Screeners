import { type FormEvent, useCallback, useEffect, useState } from 'react'
import { Dialog } from '../../components/Dialog'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import { type PushDevice, pushApi } from '../../lib/api'
import { timeAgo } from '../../lib/format'
import { passkeyErrorMessage } from '../../lib/passkeys'
import { disablePush } from '../../lib/push'
import { showToast } from '../../lib/toast'
import { useAlertsStore } from '../alerts/store'
import styles from './Account.module.css'
import { EmailSettings } from './EmailSignIn'
import { useAccountStore } from './store'

export function SettingsDialog() {
  const me = useAccountStore((s) => s.me)
  const close = useAccountStore((s) => s.close)
  const rename = useAccountStore((s) => s.rename)
  const addPasskey = useAccountStore((s) => s.addPasskey)
  const removePasskey = useAccountStore((s) => s.removePasskey)
  const signOutEverywhere = useAccountStore((s) => s.signOutEverywhere)
  const deleteAccount = useAccountStore((s) => s.deleteAccount)
  const emailSignIn = useAccountStore((s) => s.emailSignIn)
  const [name, setName] = useState(me?.display_name ?? '')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [confirmDelete, setConfirmDelete] = useState(false)

  if (!me) return null

  const act = async (fn: () => Promise<void>, done: string) => {
    setBusy(true)
    setError(null)
    try {
      await fn()
      showToast(done)
    } catch (err) {
      setError(passkeyErrorMessage(err))
    } finally {
      setBusy(false)
    }
  }

  const saveName = (e: FormEvent) => {
    e.preventDefault()
    const clean = name.trim()
    if (clean && clean !== me.display_name) void act(() => rename(clean), 'Name saved.')
  }

  const onlyOne = me.passkeys.length < 2

  return (
    <Dialog title="Account and passkeys" onClose={close}>
      <section className={styles.section}>
        <h3>Display name</h3>
        <form className={styles.inline} onSubmit={saveName}>
          <input
            className={ui.input}
            value={name}
            maxLength={64}
            aria-label="Display name"
            onChange={(e) => setName(e.target.value)}
          />
          <button
            type="submit"
            className={ui.button}
            disabled={busy || !name.trim() || name.trim() === me.display_name}
          >
            Save
          </button>
        </form>
      </section>

      <section className={styles.section}>
        <h3>Passkeys</h3>
        <p className={styles.hint}>
          Add one on each device you use, or keep one in a password manager that syncs. With two or
          more you can remove an old one.
        </p>
        <ul className={styles.list}>
          {me.passkeys.map((p) => (
            <li key={p.id} className={styles.item}>
              {icons.key}
              <div className={styles.itemText}>
                <strong>{p.name}</strong>
                <span>
                  Added {timeAgo(p.created_at)} ·{' '}
                  {p.last_used_at ? `last used ${timeAgo(p.last_used_at)}` : 'not used yet'}
                </span>
              </div>
              <button
                type="button"
                className={ui.button}
                disabled={busy || onlyOne}
                title={onlyOne ? 'Add another passkey before removing this one' : undefined}
                onClick={() => act(() => removePasskey(p.id), 'Passkey removed.')}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
        <div>
          <button
            type="button"
            className={ui.button}
            disabled={busy}
            onClick={() => act(addPasskey, 'Passkey added.')}
          >
            {icons.plus}
            Add a passkey
          </button>
        </div>
      </section>

      {emailSignIn && <EmailSettings />}

      <PushDevices />

      <section className={styles.section}>
        <h3>Sessions</h3>
        <p className={styles.hint}>Signs out every browser where this account is open.</p>
        <div>
          <button
            type="button"
            className={ui.button}
            disabled={busy}
            onClick={() => act(signOutEverywhere, 'Signed out on every device.')}
          >
            {icons.signOut}
            Sign out on all devices
          </button>
        </div>
      </section>

      <section className={`${styles.section} ${styles.danger}`}>
        <h3>Delete account</h3>
        <p className={styles.hint}>
          Removes your account, passkeys, saved screens, alerts and synced settings from the server.
          Whatever is stored in this browser stays. This cannot be undone.
        </p>
        <div className={styles.inline}>
          {confirmDelete ? (
            <>
              <button
                type="button"
                className={`${ui.button} ${styles.dangerButton}`}
                disabled={busy}
                onClick={() => act(deleteAccount, 'Your account was deleted.')}
              >
                Yes, delete everything
              </button>
              <button type="button" className={ui.button} onClick={() => setConfirmDelete(false)}>
                Keep my account
              </button>
            </>
          ) : (
            <button
              type="button"
              className={`${ui.button} ${styles.dangerButton}`}
              onClick={() => setConfirmDelete(true)}
            >
              Delete account…
            </button>
          )}
        </div>
      </section>

      {error && (
        <p role="alert" className={styles.error}>
          {error}
        </p>
      )}
    </Dialog>
  )
}

/** Browsers that get alerts with Web Push. Hidden when the server has no push. */
function PushDevices() {
  const [devices, setDevices] = useState<PushDevice[] | null>(null)
  const [busy, setBusy] = useState(false)
  const setPush = useAlertsStore((s) => s.setPush)

  const refresh = useCallback(() => {
    pushApi
      .devices()
      .then(setDevices)
      .catch(() => setDevices(null))
  }, [])
  useEffect(refresh, [refresh])

  if (devices == null) return null

  const remove = async (device: PushDevice) => {
    setBusy(true)
    try {
      if (device.current) {
        await disablePush()
        setPush('off')
      } else {
        await pushApi.remove(device.id)
      }
      showToast('Push turned off for that browser.')
    } catch (err) {
      showToast((err as Error).message)
    } finally {
      setBusy(false)
      refresh()
    }
  }

  return (
    <section className={styles.section}>
      <h3>Push notifications</h3>
      <p className={styles.hint}>
        Browsers that get your alerts even with Screeners closed. Turn it on from the bell. Signing
        out on a browser turns push off there too.
      </p>
      {devices.length === 0 ? (
        <p className={styles.hint}>No browser has push on yet.</p>
      ) : (
        <ul className={styles.list}>
          {devices.map((d) => (
            <li key={d.id} className={styles.item}>
              {icons.bell}
              <div className={styles.itemText}>
                <strong>
                  {d.label ?? 'A browser'}
                  {d.current ? ' (this browser)' : ''}
                </strong>
                <span>
                  Added {timeAgo(d.created_at)} ·{' '}
                  {d.last_ok_at ? `last alert ${timeAgo(d.last_ok_at)}` : 'nothing sent yet'}
                </span>
              </div>
              <button
                type="button"
                className={ui.button}
                disabled={busy}
                onClick={() => void remove(d)}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}
