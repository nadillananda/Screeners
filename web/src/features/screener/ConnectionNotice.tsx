import styles from './MarketStrip.module.css'
import { useScreenerStore } from './store'

const timeOf = (ms: number) =>
  new Date(ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })

/**
 * Says so when the numbers on screen stopped updating: the stream dropped,
 * or it is back but no fresh table has arrived yet.
 */
export function ConnectionNotice() {
  const loaded = useScreenerStore((s) => s.loaded)
  const fresh = useScreenerStore((s) => s.fresh)
  const status = useScreenerStore((s) => s.status)
  const lostAt = useScreenerStore((s) => s.lostAt)
  if (!loaded || fresh) return null
  return (
    <div className={styles.notice} role="status">
      {status === 'live'
        ? 'Reconnected. Waiting for fresh prices…'
        : `Connection lost${lostAt ? ` at ${timeOf(lostAt)}` : ''}. Prices are paused until we reconnect, which we keep trying.`}
    </div>
  )
}
