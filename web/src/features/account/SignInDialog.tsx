import { type FormEvent, useState } from 'react'
import { Dialog } from '../../components/Dialog'
import { icons } from '../../components/icons'
import ui from '../../components/ui.module.css'
import type { Me } from '../../lib/api'
import { passkeyBlocker, passkeyErrorMessage } from '../../lib/passkeys'
import { showToast } from '../../lib/toast'
import styles from './Account.module.css'
import { EmailSignIn } from './EmailSignIn'
import { useAccountStore } from './store'

/** Sign in and sign up share one dialog; a link switches between them. */
export function SignInDialog({ mode }: { mode: 'signIn' | 'signUp' }) {
  const reason = useAccountStore((s) => s.reason)
  const open = useAccountStore((s) => s.open)
  const close = useAccountStore((s) => s.close)
  const signIn = useAccountStore((s) => s.signIn)
  const signUp = useAccountStore((s) => s.signUp)
  const emailSignIn = useAccountStore((s) => s.emailSignIn)
  const [name, setName] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const blocker = passkeyBlocker()

  const run = async (ceremony: () => Promise<Me>, welcome: (me: Me) => string) => {
    setBusy(true)
    setError(null)
    try {
      showToast(welcome(await ceremony()))
    } catch (err) {
      setError(passkeyErrorMessage(err))
    } finally {
      setBusy(false)
    }
  }

  const submitSignUp = (e: FormEvent) => {
    e.preventDefault()
    const clean = name.trim()
    if (!clean) return
    void run(
      () => signUp(clean),
      (me) => `Welcome, ${me.display_name}. Your account is ready.`,
    )
  }

  const switchTo = (next: 'signIn' | 'signUp') => {
    setError(null)
    open(next, reason ?? undefined)
  }

  return (
    <Dialog title={mode === 'signUp' ? 'Create an account' : 'Sign in'} onClose={close}>
      {reason && <p className={styles.reason}>{reason}</p>}

      {blocker ? (
        <div className={styles.stack}>
          <p className={styles.lead}>{blocker}</p>
          {mode === 'signIn' && emailSignIn && <EmailSignIn prominent />}
        </div>
      ) : mode === 'signIn' ? (
        <div className={styles.stack}>
          <p className={styles.lead}>
            Use the passkey you saved for Screeners. Your device unlocks it with your fingerprint,
            face or screen lock. A passkey on your phone works too.
          </p>
          <button
            type="button"
            data-autofocus
            className={`${ui.button} ${ui.primary} ${styles.wide}`}
            disabled={busy}
            onClick={() => run(signIn, (me) => `Signed in as ${me.display_name}.`)}
          >
            {icons.key}
            {busy ? 'Waiting for your passkey…' : 'Sign in with a passkey'}
          </button>
          {error && (
            <p role="alert" className={styles.error}>
              {error}
            </p>
          )}
          {emailSignIn && <EmailSignIn prominent={false} />}
          <p className={styles.switch}>
            New here?{' '}
            <button type="button" className={styles.linkButton} onClick={() => switchTo('signUp')}>
              Create an account
            </button>
          </p>
        </div>
      ) : (
        <form className={styles.stack} onSubmit={submitSignUp}>
          <label className={styles.label}>
            Display name
            <input
              data-autofocus
              className={ui.input}
              value={name}
              maxLength={64}
              autoComplete="nickname"
              placeholder="What should we call you?"
              onChange={(e) => setName(e.target.value)}
            />
          </label>
          <p className={styles.hint}>Only you see it. No email and no password.</p>
          <button
            type="submit"
            className={`${ui.button} ${ui.primary} ${styles.wide}`}
            disabled={busy || !name.trim()}
          >
            {icons.key}
            {busy ? 'Waiting for your passkey…' : 'Create account with a passkey'}
          </button>
          {error && (
            <p role="alert" className={styles.error}>
              {error}
            </p>
          )}
          <ul className={styles.perks}>
            <li>Your watchlist, columns, chart settings and drawings on every device</li>
            <li>Alerts when coins start or stop matching your screens</li>
            <li>Your saved screens in one list</li>
          </ul>
          <p className={styles.switch}>
            Already have an account?{' '}
            <button type="button" className={styles.linkButton} onClick={() => switchTo('signIn')}>
              Sign in
            </button>
          </p>
        </form>
      )}

      <p className={styles.fine}>
        A passkey is a key pair kept by your device or password manager. Screeners stores only the
        public half, which cannot be used to sign in on its own.
      </p>
    </Dialog>
  )
}
