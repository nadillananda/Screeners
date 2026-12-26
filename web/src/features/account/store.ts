/**
 * The signed-in user. Accounts are optional: everything works signed out,
 * and an account adds sync across devices and alerts.
 */
import { create } from 'zustand'
import { ApiError, account, auth, fetchMe, type Me } from '../../lib/api'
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

  load: () => Promise<void>
  signUp: (displayName: string) => Promise<Me>
  signIn: () => Promise<Me>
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

    load: async () => {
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
