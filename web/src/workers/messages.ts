import type { Row } from '../lib/protocol/Row'
import type { Screen } from '../lib/protocol/Screen'

export type StreamStatus = 'connecting' | 'live' | 'offline'

/** Main thread to worker. */
export type ToWorker = { kind: 'connect'; url: string } | { kind: 'subscribe'; screen: Screen }

/** Worker to main thread. */
export type FromWorker =
  | { kind: 'status'; status: StreamStatus }
  | { kind: 'rows'; seq: number; total: number; rows: Row[] }
  | { kind: 'error'; message: string }
