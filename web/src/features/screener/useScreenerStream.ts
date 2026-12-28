import { useEffect } from 'react'
import { stream } from '../../lib/stream'
import { useScreenerStore } from './store'

/**
 * Keeps the shared stream subscribed to the current screen and copies table
 * results into the store. Mount once, near the app root.
 */
export function useScreenerStream(): void {
  useEffect(() => {
    const store = useScreenerStore.getState()
    const offs = [
      stream.on('rows', (e) => store.receiveRows(e.rows, e.total)),
      stream.on('status', (e) => store.setStatus(e.status)),
      stream.on('latency', (e) => store.setLatency(e.stats)),
      stream.on('error', (e) => store.setError(e.message)),
      stream.on('summary', (e) => store.setSummary(e.summary)),
    ]
    stream.subscribe(store.pageScreen ?? store.screen)
    const unsubscribe = useScreenerStore.subscribe((next, prev) => {
      const now = next.pageScreen ?? next.screen
      if (now !== (prev.pageScreen ?? prev.screen)) stream.subscribe(now)
    })
    return () => {
      unsubscribe()
      for (const off of offs) off()
    }
  }, [])
}
