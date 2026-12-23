import { icons } from '../../components/icons'
import { Menu } from '../../components/Menu'
import ui from '../../components/ui.module.css'
import { showToast } from '../../lib/toast'
import { useAlertsStore } from '../alerts/store'
import styles from './Account.module.css'
import { useAccountStore } from './store'

/** "Sign in" when signed out, the account menu when signed in. */
export function AccountButton() {
  const status = useAccountStore((s) => s.status)
  const me = useAccountStore((s) => s.me)
  const open = useAccountStore((s) => s.open)
  const signOut = useAccountStore((s) => s.signOut)
  const openAlerts = useAlertsStore((s) => s.openPanel)

  if (status === 'loading' || status === 'off') return null
  if (!me) {
    return (
      <button type="button" className={ui.button} onClick={() => open('signIn')}>
        {icons.user}
        Sign in
      </button>
    )
  }

  const initial = me.display_name.trim().charAt(0).toUpperCase() || '?'
  return (
    <Menu
      label="Account"
      align="right"
      trigger={(t) => (
        <button
          type="button"
          className={styles.accountButton}
          aria-label={`Account: ${me.display_name}`}
          {...t}
        >
          <span className={styles.avatar} aria-hidden="true">
            {initial}
          </span>
          <span className={styles.accountName}>{me.display_name}</span>
          {icons.chevronDown}
        </button>
      )}
    >
      {(close) => (
        <>
          <p className={styles.menuHead}>
            Signed in as <strong>{me.display_name}</strong>
          </p>
          <button
            type="button"
            role="menuitem"
            className={ui.menuItem}
            onClick={() => {
              close()
              openAlerts()
            }}
          >
            {icons.bell}
            Alerts
          </button>
          <button
            type="button"
            role="menuitem"
            className={ui.menuItem}
            onClick={() => {
              close()
              open('screens')
            }}
          >
            {icons.link}
            My screens
          </button>
          <button
            type="button"
            role="menuitem"
            className={ui.menuItem}
            onClick={() => {
              close()
              open('settings')
            }}
          >
            {icons.key}
            Account and passkeys
          </button>
          <button
            type="button"
            role="menuitem"
            className={ui.menuItem}
            onClick={() => {
              close()
              signOut()
                .then(() => showToast('Signed out. What is saved in this browser stays here.'))
                .catch(() => showToast('Signed out on this device.'))
            }}
          >
            {icons.signOut}
            Sign out
          </button>
        </>
      )}
    </Menu>
  )
}
