import type { Candle } from '../lib/protocol/Candle'
import type { Interval } from '../lib/protocol/Interval'
import type { MarketSummary } from '../lib/protocol/MarketSummary'
import type { Row } from '../lib/protocol/Row'
import type { Screen } from '../lib/protocol/Screen'

export type StreamStatus = 'connecting' | 'live' | 'offline'

/** Main thread to worker. */
export type ToWorker =
  | { kind: 'connect'; url: string }
  | { kind: 'subscribe'; screen: Screen }
  | { kind: 'watchCandles'; pairId: string; interval: Interval }
  | { kind: 'unwatchCandles' }

/** Worker to main thread. */
export type FromWorker =
  | { kind: 'status'; status: StreamStatus }
  | { kind: 'rows'; seq: number; total: number; rows: Row[] }
  | { kind: 'error'; message: string }
  | { kind: 'summary'; summary: MarketSummary }
  | { kind: 'pairRow'; row: Row }
  | { kind: 'candle'; pairId: string; interval: Interval; candle: Candle; closed: boolean }
  /** History may have a gap (reconnect); the chart should reload it. */
  | { kind: 'resync'; pairId: string; interval: Interval }
