import { useEffect } from 'react'
import { streamUrl } from '../../lib/api'
import type { FromWorker, ToWorker } from '../../workers/messages'
import { useScreenerStore } from './store'

/**
 * Starts the stream worker, keeps it subscribed to the current screen and
 * copies its output into the store. Mount once, near the app root.
 */
export function useScreenerStream(): void {
  useEffect(() => {
    const worker = new Worker(new URL('../../workers/stream.worker.ts', import.meta.url), {
      type: 'module',
    })
    const post = (msg: ToWorker) => worker.postMessage(msg)
    const store = useScreenerStore.getState()

    worker.onmessage = (event: MessageEvent<FromWorker>) => {
      const msg = event.data
      switch (msg.kind) {
        case 'rows':
          store.receiveRows(msg.rows, msg.total)
          break
        case 'status':
          store.setStatus(msg.status)
          break
        case 'error':
          store.setError(msg.message)
          break
      }
    }

    post({ kind: 'connect', url: streamUrl() })
    post({ kind: 'subscribe', screen: store.screen })
    const unsubscribe = useScreenerStore.subscribe((next, prev) => {
      if (next.screen !== prev.screen) post({ kind: 'subscribe', screen: next.screen })
    })

    return () => {
      unsubscribe()
      worker.terminate()
    }
  }, [])
}
