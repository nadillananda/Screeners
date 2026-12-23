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
      stream.on('error', (e) => store.setError(e.message)),
      stream.on('summary', (e) => store.setSummary(e.summary)),
    ]
    stream.subscribe(store.screen)
    const unsubscribe = useScreenerStore.subscribe((next, prev) => {
      if (next.screen !== prev.screen) stream.subscribe(next.screen)
    })
    return () => {
      unsubscribe()
      for (const off of offs) off()
    }
  }, [])
}
