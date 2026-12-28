import type { AlertEvent } from '../lib/protocol/AlertEvent'
import type { Candle } from '../lib/protocol/Candle'
import type { Interval } from '../lib/protocol/Interval'
import type { MarketSummary } from '../lib/protocol/MarketSummary'
import type { OrderBook } from '../lib/protocol/OrderBook'
import type { Row } from '../lib/protocol/Row'
import type { Screen } from '../lib/protocol/Screen'
import type { TradePrint } from '../lib/protocol/TradePrint'
import type { LatencyStats } from './latency'

export type StreamStatus = 'connecting' | 'live' | 'offline'

/** Main thread to worker. */
export type ToWorker =
  | { kind: 'connect'; url: string }
  | { kind: 'subscribe'; screen: Screen }
  /** Every candle feed the page wants now; replaces the previous list. */
  | { kind: 'watchSet'; streams: { pairId: string; interval: Interval }[] }
  /** Open a fresh socket, e.g. after signing in so alerts reach this tab. */
  | { kind: 'reconnect' }
  /** Order book and large trades for one pair, or `pairId: null` to stop. */
  | { kind: 'watchDepth'; pairId: string | null; book: boolean; trades: boolean; minQuote: number }

/** Worker to main thread. */
export type FromWorker =
  | { kind: 'status'; status: StreamStatus }
  | { kind: 'latency'; stats: LatencyStats }
  | { kind: 'rows'; seq: number; total: number; rows: Row[] }
  | { kind: 'error'; message: string }
  | { kind: 'summary'; summary: MarketSummary }
  | { kind: 'pairRow'; row: Row }
  | { kind: 'candle'; pairId: string; interval: Interval; candle: Candle; closed: boolean }
  /** History may have a gap (reconnect); the chart should reload it. */
  | { kind: 'resync'; pairId: string; interval: Interval }
  /** A coin entered or left one of the signed-in user's alert screens. */
  | { kind: 'alert'; alert: AlertEvent }
  | { kind: 'book'; pairId: string; book: OrderBook }
  | { kind: 'trades'; pairId: string; trades: TradePrint[] }
