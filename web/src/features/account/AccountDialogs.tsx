import { MyScreensDialog } from './MyScreensDialog'
import { SettingsDialog } from './SettingsDialog'
import { SignInDialog } from './SignInDialog'
import { useAccountStore } from './store'

/** Whichever account dialog is open. Lives once at the app root. */
export function AccountDialogs() {
  const dialog = useAccountStore((s) => s.dialog)
  const signedIn = useAccountStore((s) => s.status === 'signedIn')
  if (dialog === 'signIn' || dialog === 'signUp') {
    return signedIn ? null : <SignInDialog key={dialog} mode={dialog} />
  }
  if (!signedIn) return null
  if (dialog === 'settings') return <SettingsDialog />
  if (dialog === 'screens') return <MyScreensDialog />
  return null
}
