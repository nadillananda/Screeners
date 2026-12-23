/**
 * Indicator catalog: what each indicator is called, where it is drawn, which
 * settings it takes and how to compute its lines from bars.
 */
import type { Bar } from '../types'
import {
  atr,
  bollinger,
  cci,
  ema,
  macd,
  obv,
  psar,
  rsi,
  type Series,
  sma,
  stochastic,
  type VwapAnchor,
  vwap,
  wma,
} from './math'

export type IndicatorKind =
  | 'volume'
  | 'sma'
  | 'ema'
  | 'wma'
  | 'bb'
  | 'vwap'
  | 'psar'
  | 'rsi'
  | 'macd'
  | 'stoch'
  | 'atr'
  | 'obv'
  | 'cci'

export type Tone = 'up' | 'down'

export interface Output {
  key: string
  label: string
  style: 'line' | 'histogram' | 'dots'
  color: string
  values: Series
  /** Per-bar up/down coloring, for volume and histograms. */
  tones?: Tone[]
  /** Thinner, softer line, e.g. Bollinger outer bands. */
  faint?: boolean
}

export interface ParamDef {
  key: string
  label: string
  min: number
  max: number
  step: number
  default: number
  /** Show a select with these labels instead of a number input. */
  options?: string[]
}

export interface IndicatorDef {
  kind: IndicatorKind
  name: string
  group: 'Trend' | 'Momentum' | 'Volatility' | 'Volume'
  description: string
  /** `overlay` draws on the price chart, `pane` gets its own panel below. */
  placement: 'overlay' | 'pane'
  params: ParamDef[]
  /** Reference lines drawn across the pane, e.g. RSI 30 and 70. */
  guides?: number[]
  label(p: Params): string
  compute(bars: readonly Bar[], p: Params, color: string): Output[]
}

export type Params = Record<string, number>

export interface IndicatorInstance {
  id: string
  kind: IndicatorKind
  params: Params
  color: string
  visible: boolean
}

/** Line colors that read well on both themes. */
export const PALETTE = ['#4c9dff', '#f5a524', '#c084fc', '#22c3c3', '#f472b6', '#a3e635']
const SECOND = '#f5a524'

const period = (def: number, max = 500): ParamDef => ({
  key: 'period',
  label: 'Length',
  min: 1,
  max,
  step: 1,
  default: def,
})

const closes = (bars: readonly Bar[]) => bars.map((b) => b.close)
const tones = (values: Series): Tone[] => values.map((v) => ((v ?? 0) >= 0 ? 'up' : 'down'))
const n = (p: Params, key: string, fallback: number) => p[key] ?? fallback

const VWAP_ANCHORS: VwapAnchor[] = ['day', 'week', 'month']

export const INDICATORS: Record<IndicatorKind, IndicatorDef> = {
  volume: {
    kind: 'volume',
    name: 'Volume',
    group: 'Volume',
    description: 'Traded amount per bar, colored by whether the bar closed up or down.',
    placement: 'overlay',
    params: [],
    label: () => 'Volume',
    compute: (bars, _p, color) => [
      {
        key: 'volume',
        label: 'Vol',
        style: 'histogram',
        color,
        values: bars.map((b) => b.volume),
        tones: bars.map((b) => (b.close >= b.open ? 'up' : 'down')),
      },
    ],
  },
  sma: {
    kind: 'sma',
    name: 'Simple moving average',
    group: 'Trend',
    description: 'Average close over the last N bars.',
    placement: 'overlay',
    params: [period(50)],
    label: (p) => `SMA ${n(p, 'period', 50)}`,
    compute: (bars, p, color) => [
      {
        key: 'sma',
        label: 'SMA',
        style: 'line',
        color,
        values: sma(closes(bars), n(p, 'period', 50)),
      },
    ],
  },
  ema: {
    kind: 'ema',
    name: 'Exponential moving average',
    group: 'Trend',
    description: 'Moving average that gives recent bars more weight, so it turns faster.',
    placement: 'overlay',
    params: [period(20)],
    label: (p) => `EMA ${n(p, 'period', 20)}`,
    compute: (bars, p, color) => [
      {
        key: 'ema',
        label: 'EMA',
        style: 'line',
        color,
        values: ema(closes(bars), n(p, 'period', 20)),
      },
    ],
  },
  wma: {
    kind: 'wma',
    name: 'Weighted moving average',
    group: 'Trend',
    description: 'Moving average with linearly rising weights toward the newest bar.',
    placement: 'overlay',
    params: [period(20)],
    label: (p) => `WMA ${n(p, 'period', 20)}`,
    compute: (bars, p, color) => [
      {
        key: 'wma',
        label: 'WMA',
        style: 'line',
        color,
        values: wma(closes(bars), n(p, 'period', 20)),
      },
    ],
  },
  bb: {
    kind: 'bb',
    name: 'Bollinger Bands',
    group: 'Volatility',
    description: 'A moving average with bands a set number of standard deviations away.',
    placement: 'overlay',
    params: [
      period(20),
      { key: 'mult', label: 'Deviations', min: 0.5, max: 5, step: 0.5, default: 2 },
    ],
    label: (p) => `BB ${n(p, 'period', 20)} ${n(p, 'mult', 2)}`,
    compute: (bars, p, color) => {
      const b = bollinger(closes(bars), n(p, 'period', 20), n(p, 'mult', 2))
      return [
        { key: 'upper', label: 'Upper', style: 'line', color, values: b.upper, faint: true },
        { key: 'mid', label: 'Basis', style: 'line', color, values: b.mid },
        { key: 'lower', label: 'Lower', style: 'line', color, values: b.lower, faint: true },
      ]
    },
  },
  vwap: {
    kind: 'vwap',
    name: 'VWAP',
    group: 'Volume',
    description: 'Volume-weighted average price, restarting each day, week or month (UTC).',
    placement: 'overlay',
    params: [
      {
        key: 'anchor',
        label: 'Resets every',
        min: 0,
        max: 2,
        step: 1,
        default: 0,
        options: ['Day', 'Week', 'Month'],
      },
    ],
    label: (p) => `VWAP ${['D', 'W', 'M'][n(p, 'anchor', 0)] ?? 'D'}`,
    compute: (bars, p, color) => [
      {
        key: 'vwap',
        label: 'VWAP',
        style: 'line',
        color,
        values: vwap(bars, VWAP_ANCHORS[n(p, 'anchor', 0)] ?? 'day'),
      },
    ],
  },
  psar: {
    kind: 'psar',
    name: 'Parabolic SAR',
    group: 'Trend',
    description: 'Trailing stop dots that flip side when the trend reverses.',
    placement: 'overlay',
    params: [
      { key: 'step', label: 'Step', min: 0.005, max: 0.1, step: 0.005, default: 0.02 },
      { key: 'max', label: 'Maximum', min: 0.05, max: 1, step: 0.05, default: 0.2 },
    ],
    label: (p) => `SAR ${n(p, 'step', 0.02)} ${n(p, 'max', 0.2)}`,
    compute: (bars, p, color) => [
      {
        key: 'psar',
        label: 'SAR',
        style: 'dots',
        color,
        values: psar(bars, n(p, 'step', 0.02), n(p, 'max', 0.2)),
      },
    ],
  },
  rsi: {
    kind: 'rsi',
    name: 'Relative Strength Index',
    group: 'Momentum',
    description: 'Momentum from 0 to 100. Above 70 is often called overbought, below 30 oversold.',
    placement: 'pane',
    params: [period(14, 200)],
    guides: [30, 50, 70],
    label: (p) => `RSI ${n(p, 'period', 14)}`,
    compute: (bars, p, color) => [
      {
        key: 'rsi',
        label: 'RSI',
        style: 'line',
        color,
        values: rsi(closes(bars), n(p, 'period', 14)),
      },
    ],
  },
  macd: {
    kind: 'macd',
    name: 'MACD',
    group: 'Momentum',
    description: 'Gap between a fast and a slow EMA, with a signal line and histogram.',
    placement: 'pane',
    params: [
      { key: 'fast', label: 'Fast', min: 1, max: 200, step: 1, default: 12 },
      { key: 'slow', label: 'Slow', min: 2, max: 400, step: 1, default: 26 },
      { key: 'signal', label: 'Signal', min: 1, max: 200, step: 1, default: 9 },
    ],
    guides: [0],
    label: (p) => `MACD ${n(p, 'fast', 12)} ${n(p, 'slow', 26)} ${n(p, 'signal', 9)}`,
    compute: (bars, p, color) => {
      const m = macd(closes(bars), n(p, 'fast', 12), n(p, 'slow', 26), n(p, 'signal', 9))
      return [
        {
          key: 'hist',
          label: 'Hist',
          style: 'histogram',
          color,
          values: m.hist,
          tones: tones(m.hist),
        },
        { key: 'macd', label: 'MACD', style: 'line', color, values: m.line },
        { key: 'signal', label: 'Signal', style: 'line', color: SECOND, values: m.signal },
      ]
    },
  },
  stoch: {
    kind: 'stoch',
    name: 'Stochastic',
    group: 'Momentum',
    description: 'Where the close sits within the recent high-low range, 0 to 100.',
    placement: 'pane',
    params: [
      period(14, 200),
      { key: 'smooth', label: '%K smoothing', min: 1, max: 20, step: 1, default: 3 },
      { key: 'd', label: '%D length', min: 1, max: 20, step: 1, default: 3 },
    ],
    guides: [20, 80],
    label: (p) => `Stoch ${n(p, 'period', 14)} ${n(p, 'smooth', 3)} ${n(p, 'd', 3)}`,
    compute: (bars, p, color) => {
      const s = stochastic(bars, n(p, 'period', 14), n(p, 'smooth', 3), n(p, 'd', 3))
      return [
        { key: 'k', label: '%K', style: 'line', color, values: s.k },
        { key: 'd', label: '%D', style: 'line', color: SECOND, values: s.d },
      ]
    },
  },
  atr: {
    kind: 'atr',
    name: 'Average True Range',
    group: 'Volatility',
    description: 'Average size of a bar including gaps. Useful for sizing stops.',
    placement: 'pane',
    params: [period(14, 200)],
    label: (p) => `ATR ${n(p, 'period', 14)}`,
    compute: (bars, p, color) => [
      { key: 'atr', label: 'ATR', style: 'line', color, values: atr(bars, n(p, 'period', 14)) },
    ],
  },
  obv: {
    kind: 'obv',
    name: 'On-balance volume',
    group: 'Volume',
    description: 'Running total that adds volume on up bars and subtracts it on down bars.',
    placement: 'pane',
    params: [],
    label: () => 'OBV',
    compute: (bars, _p, color) => [
      { key: 'obv', label: 'OBV', style: 'line', color, values: obv(bars) },
    ],
  },
  cci: {
    kind: 'cci',
    name: 'Commodity Channel Index',
    group: 'Momentum',
    description:
      'Distance of price from its average, scaled so most values fall between -100 and 100.',
    placement: 'pane',
    params: [period(20, 200)],
    guides: [-100, 0, 100],
    label: (p) => `CCI ${n(p, 'period', 20)}`,
    compute: (bars, p, color) => [
      { key: 'cci', label: 'CCI', style: 'line', color, values: cci(bars, n(p, 'period', 20)) },
    ],
  },
}

export const INDICATOR_LIST: IndicatorDef[] = Object.values(INDICATORS)

export function defaultParams(kind: IndicatorKind): Params {
  return Object.fromEntries(INDICATORS[kind].params.map((p) => [p.key, p.default]))
}

/** Clamps edited settings into each parameter's allowed range. */
export function cleanParams(kind: IndicatorKind, params: Params): Params {
  const out: Params = {}
  for (const def of INDICATORS[kind].params) {
    const raw = params[def.key]
    const v = typeof raw === 'number' && Number.isFinite(raw) ? raw : def.default
    out[def.key] = Math.min(def.max, Math.max(def.min, v))
  }
  return out
}
