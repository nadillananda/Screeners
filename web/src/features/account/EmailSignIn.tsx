import { type FormEvent, useState } from 'react'
import ui from '../../components/ui.module.css'
import { showToast } from '../../lib/toast'
import styles from './Account.module.css'
import { useAccountStore } from './store'

/**
 * Sign in with a link or code sent by email, for people away from their
 * passkeys. Works for accounts that added a confirmed address in settings.
 */
export function EmailSignIn({ prominent }: { prominent: boolean }) {
  const startEmail = useAccountStore((s) => s.startEmail)
  const finishEmail = useAccountStore((s) => s.finishEmail)
  const [email, setEmail] = useState('')
  const [code, setCode] = useState('')
  const [sentTo, setSentTo] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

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

  const send = (e: FormEvent) => {
    e.preventDefault()
    const address = email.trim()
    if (!address) return
    void run(async () => {
      await startEmail(address)
      setSentTo(address)
    })
  }

  const confirm = (e: FormEvent) => {
    e.preventDefault()
    if (!sentTo) return
    void run(async () => {
      const me = await finishEmail({ email: sentTo, code: code.trim() })
      showToast(`Signed in as ${me.display_name}.`)
    })
  }

  return (
    <section className={styles.emailBox} aria-label="Sign in by email">
      {!sentTo ? (
        <form className={styles.stack} onSubmit={send}>
          <p className={prominent ? styles.lead : styles.hint}>
            {prominent
              ? 'You can sign in with a link sent to the email address on your account.'
              : 'No passkey with you? Get a sign-in link by email. This works once you have added an address in your account settings.'}
          </p>
          <div className={styles.inline}>
            <input
              className={ui.input}
              type="email"
              autoComplete="email"
              placeholder="you@example.com"
              aria-label="Email address"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
            />
            <button type="submit" className={ui.button} disabled={busy || !email.trim()}>
              {busy ? 'Sending…' : 'Email me a link'}
            </button>
          </div>
        </form>
      ) : (
        <form className={styles.stack} onSubmit={confirm}>
          <p className={styles.hint}>
            If {sentTo} belongs to an account, a link is on its way. It works for 15 minutes. Open
            it on this device, or type the 6-digit code from the email here.
          </p>
          <div className={styles.inline}>
            <input
              className={ui.input}
              inputMode="numeric"
              autoComplete="one-time-code"
              placeholder="123456"
              aria-label="Code from the email"
              maxLength={6}
              value={code}
              onChange={(e) => setCode(e.target.value.replace(/\D/g, ''))}
            />
            <button type="submit" className={ui.button} disabled={busy || code.length !== 6}>
              {busy ? 'Checking…' : 'Sign in'}
            </button>
          </div>
          <button
            type="button"
            className={styles.linkButton}
            onClick={() => {
              setSentTo(null)
              setCode('')
            }}
          >
            Use another address
          </button>
        </form>
      )}
      {error && (
        <p role="alert" className={styles.error}>
          {error}
        </p>
      )}
    </section>
  )
}

/** Settings: the confirmed address used for email sign-in. */
export function EmailSettings() {
  const me = useAccountStore((s) => s.me)
  const addEmail = useAccountStore((s) => s.addEmail)
  const verifyEmail = useAccountStore((s) => s.verifyEmail)
  const removeEmail = useAccountStore((s) => s.removeEmail)
  const [email, setEmail] = useState('')
  const [code, setCode] = useState('')
  const [sentTo, setSentTo] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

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

  return (
    <section className={styles.section}>
      <h3>Email sign-in</h3>
      <p className={styles.hint}>
        A backup for when your passkeys are not at hand: a sign-in link and code sent to this
        address. It is only used for signing in.
      </p>
      {me?.email ? (
        <div className={styles.inline}>
          <span>
            Signing in by email to <b>{me.email}</b>
          </span>
          <button
            type="button"
            className={ui.button}
            disabled={busy}
            onClick={() =>
              void run(async () => {
                await removeEmail()
                showToast('Email sign-in turned off.')
              })
            }
          >
            Remove
          </button>
        </div>
      ) : !sentTo ? (
        <form
          className={styles.inline}
          onSubmit={(e) => {
            e.preventDefault()
            const address = email.trim()
            if (!address) return
            void run(async () => {
              await addEmail(address)
              setSentTo(address)
            })
          }}
        >
          <input
            className={ui.input}
            type="email"
            autoComplete="email"
            placeholder="you@example.com"
            aria-label="Email address for signing in"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
          />
          <button type="submit" className={ui.button} disabled={busy || !email.trim()}>
            {busy ? 'Sending…' : 'Send a code'}
          </button>
        </form>
      ) : (
        <form
          className={styles.stack}
          onSubmit={(e) => {
            e.preventDefault()
            void run(async () => {
              await verifyEmail({ code: code.trim() })
              setSentTo(null)
              setCode('')
              showToast('Email confirmed. You can sign in with it now.')
            })
          }}
        >
          <p className={styles.hint}>
            We sent a 6-digit code to {sentTo}. Type it here, or open the link in the email.
          </p>
          <div className={styles.inline}>
            <input
              className={ui.input}
              inputMode="numeric"
              autoComplete="one-time-code"
              placeholder="123456"
              aria-label="Code from the email"
              maxLength={6}
              value={code}
              onChange={(e) => setCode(e.target.value.replace(/\D/g, ''))}
            />
            <button type="submit" className={ui.button} disabled={busy || code.length !== 6}>
              Confirm
            </button>
          </div>
        </form>
      )}
      {error && (
        <p role="alert" className={styles.error}>
          {error}
        </p>
      )}
    </section>
  )
}
