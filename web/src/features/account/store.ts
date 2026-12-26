/**
 * The signed-in user. Accounts are optional: everything works signed out,
 * and an account adds sync across devices and alerts.
 */
import { create } from 'zustand'
import { ApiError, account, auth, type EmailProof, fetchMe, type Me } from '../../lib/api'
import { createPasskey, deviceLabel, getPasskey } from '../../lib/passkeys'
import { disablePush } from '../../lib/push'
import { stream } from '../../lib/stream'

/** `off` means the server runs without a database, so there are no accounts. */
export type AccountStatus = 'loading' | 'signedOut' | 'signedIn' | 'off'
export type AccountDialog = 'signIn' | 'signUp' | 'settings' | 'screens'

interface AccountState {
  status: AccountStatus
  me: Me | null
  dialog: AccountDialog | null
  /** Why sign-in was asked for, e.g. "Sign in to get alerts". */
  reason: string | null
  /** The server can send sign-in links by email. */
  emailSignIn: boolean

  load: () => Promise<void>
  signUp: (displayName: string) => Promise<Me>
  signIn: () => Promise<Me>
  /** Asks for a sign-in link. The answer is the same whether or not an account uses the address. */
  startEmail: (email: string) => Promise<void>
  finishEmail: (proof: EmailProof) => Promise<Me>
  addEmail: (email: string) => Promise<void>
  verifyEmail: (proof: { token: string } | { code: string }) => Promise<void>
  removeEmail: () => Promise<void>
  signOut: () => Promise<void>
  signOutEverywhere: () => Promise<void>
  deleteAccount: () => Promise<void>
  rename: (displayName: string) => Promise<void>
  addPasskey: () => Promise<void>
  removePasskey: (id: string) => Promise<void>
  open: (dialog: AccountDialog, reason?: string) => void
  close: () => void
}

export const useAccountStore = create<AccountState>()((set, get) => {
  const signedIn = (me: Me) => {
    set({ me, status: 'signedIn', dialog: null, reason: null })
    // The socket picks up the session cookie only when it opens.
    stream.reconnect()
    return me
  }
  const signedOut = () => {
    set({ me: null, status: 'signedOut', dialog: null })
    stream.reconnect()
  }

  return {
    status: 'loading',
    me: null,
    dialog: null,
    reason: null,
    emailSignIn: false,

    load: async () => {
      auth
        .methods()
        .then((m) => set({ emailSignIn: m.email }))
        .catch(() => set({ emailSignIn: false }))
      try {
        const me = await fetchMe()
        set({ me, status: me ? 'signedIn' : 'signedOut' })
      } catch (err) {
        const off = err instanceof ApiError && err.status === 503
        set({ me: null, status: off ? 'off' : 'signedOut' })
      }
    },
    signUp: async (displayName) => {
      const options = await auth.registerStart(displayName)
      const credential = await createPasskey(options)
      return signedIn(await auth.registerFinish(credential, deviceLabel()))
    },
    signIn: async () => {
      const options = await auth.loginStart()
      const credential = await getPasskey(options)
      return signedIn(await auth.loginFinish(credential))
    },
    startEmail: (email) => auth.emailStart(email),
    finishEmail: async (proof) => signedIn(await auth.emailFinish(proof)),
    addEmail: (email) => account.addEmail(email),
    verifyEmail: async (proof) => {
      set({ me: await account.verifyEmail(proof) })
    },
    removeEmail: async () => {
      set({ me: await account.removeEmail() })
    },
    signOut: async () => {
      try {
        await auth.logout()
      } finally {
        signedOut()
      }
    },
    signOutEverywhere: async () => {
      await account.signOutEverywhere()
      signedOut()
    },
    deleteAccount: async () => {
      await account.remove()
      signedOut()
      // The server already forgot this browser; drop its subscription too.
      void disablePush().catch(() => {})
    },
    rename: async (displayName) => {
      set({ me: await account.rename(displayName) })
    },
    addPasskey: async () => {
      const options = await account.passkeyStart()
      const credential = await createPasskey(options)
      set({ me: await account.passkeyFinish(credential, deviceLabel()) })
    },
    removePasskey: async (id) => {
      set({ me: await account.removePasskey(id) })
    },
    open: (dialog, reason) => {
      if (get().status === 'off') return
      set({ dialog, reason: reason ?? null })
    },
    close: () => set({ dialog: null, reason: null }),
  }
})
