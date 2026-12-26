/**
 * Indicator catalog: what each indicator is called, where it is drawn, which
 * settings it takes and how to compute its lines from bars.
 */
import type { Bar } from '../types'
import {
  aroon,
  cmf,
  dmi,
  donchian,
  hma,
  keltner,
  mfi,
  pivots,
  roc,
  stochRsi,
  supertrend,
  vwma,
  williamsR,
} from './extra'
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
  | 'hma'
  | 'vwma'
  | 'supertrend'
  | 'keltner'
  | 'donchian'
  | 'pivots'
  | 'vp'
  | 'adx'
  | 'stochrsi'
  | 'mfi'
  | 'willr'
  | 'roc'
  | 'aroon'
  | 'cmf'

export type Tone = 'up' | 'down'

export interface Output {
  key: string
  label: string
  /** `step` draws flat levels that jump between periods (pivots). */
  style: 'line' | 'histogram' | 'dots' | 'step'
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
  /** Drawn by the chart itself instead of from `compute` (volume profile). */
  custom?: 'volumeProfile'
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
const THIRD = '#c084fc'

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

const anchorParam = (label: string): ParamDef => ({
  key: 'anchor',
  label,
  min: 0,
  max: 2,
  step: 1,
  default: 0,
  options: ['Day', 'Week', 'Month'],
})

const line = (
  key: string,
  label: string,
  color: string,
  values: Series,
  faint = false,
): Output => ({
  key,
  label,
  style: 'line',
  color,
  values,
  faint,
})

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
  hma: {
    kind: 'hma',
    name: 'Hull moving average',
    group: 'Trend',
    description: 'A moving average built from weighted averages so it follows price closely.',
    placement: 'overlay',
    params: [period(21)],
    label: (p) => `HMA ${n(p, 'period', 21)}`,
    compute: (bars, p, color) => [line('hma', 'HMA', color, hma(closes(bars), n(p, 'period', 21)))],
  },
  vwma: {
    kind: 'vwma',
    name: 'Volume-weighted moving average',
    group: 'Volume',
    description: 'Average close where bars with more volume count more.',
    placement: 'overlay',
    params: [period(20)],
    label: (p) => `VWMA ${n(p, 'period', 20)}`,
    compute: (bars, p, color) => [line('vwma', 'VWMA', color, vwma(bars, n(p, 'period', 20)))],
  },
  supertrend: {
    kind: 'supertrend',
    name: 'SuperTrend',
    group: 'Trend',
    description:
      'A trailing line under price in an uptrend and over it in a downtrend, based on ATR.',
    placement: 'overlay',
    params: [
      { key: 'period', label: 'ATR length', min: 1, max: 200, step: 1, default: 10 },
      { key: 'mult', label: 'Multiplier', min: 0.5, max: 10, step: 0.5, default: 3 },
    ],
    label: (p) => `SuperTrend ${n(p, 'period', 10)} ${n(p, 'mult', 3)}`,
    compute: (bars, p, color) => {
      const st = supertrend(bars, n(p, 'period', 10), n(p, 'mult', 3))
      return [
        {
          key: 'supertrend',
          label: 'ST',
          style: 'line',
          color,
          values: st.line,
          tones: st.up.map((u) => (u ? 'up' : 'down')),
        },
      ]
    },
  },
  keltner: {
    kind: 'keltner',
    name: 'Keltner Channels',
    group: 'Volatility',
    description: 'An EMA with bands a multiple of the average true range away.',
    placement: 'overlay',
    params: [
      period(20),
      { key: 'mult', label: 'Multiplier', min: 0.5, max: 5, step: 0.5, default: 2 },
      { key: 'atr', label: 'ATR length', min: 1, max: 200, step: 1, default: 10 },
    ],
    label: (p) => `KC ${n(p, 'period', 20)} ${n(p, 'mult', 2)}`,
    compute: (bars, p, color) => {
      const k = keltner(bars, n(p, 'period', 20), n(p, 'mult', 2), n(p, 'atr', 10))
      return [
        line('upper', 'Upper', color, k.upper, true),
        line('mid', 'Basis', color, k.mid),
        line('lower', 'Lower', color, k.lower, true),
      ]
    },
  },
  donchian: {
    kind: 'donchian',
    name: 'Donchian Channels',
    group: 'Volatility',
    description: 'The highest high and lowest low of the last N bars, and their midpoint.',
    placement: 'overlay',
    params: [period(20)],
    label: (p) => `DC ${n(p, 'period', 20)}`,
    compute: (bars, p, color) => {
      const d = donchian(bars, n(p, 'period', 20))
      return [
        line('upper', 'Upper', color, d.upper),
        line('mid', 'Basis', color, d.mid, true),
        line('lower', 'Lower', color, d.lower),
      ]
    },
  },
  pivots: {
    kind: 'pivots',
    name: 'Pivot points',
    group: 'Trend',
    description:
      'Floor-trader support and resistance levels from the previous day, week or month (UTC).',
    placement: 'overlay',
    params: [anchorParam('From the previous')],
    label: (p) => `Pivots ${['D', 'W', 'M'][n(p, 'anchor', 0)] ?? 'D'}`,
    compute: (bars, p, color) => {
      const lv = pivots(bars, VWAP_ANCHORS[n(p, 'anchor', 0)] ?? 'day')
      const step = (key: string, label: string, values: Series, faint = false): Output => ({
        key,
        label,
        style: 'step',
        color,
        values,
        faint,
      })
      return [
        step('p', 'P', lv.p),
        step('r1', 'R1', lv.r1),
        step('s1', 'S1', lv.s1),
        step('r2', 'R2', lv.r2, true),
        step('s2', 'S2', lv.s2, true),
        step('r3', 'R3', lv.r3, true),
        step('s3', 'S3', lv.s3, true),
      ]
    },
  },
  vp: {
    kind: 'vp',
    name: 'Volume profile (visible range)',
    group: 'Volume',
    description:
      'How much traded at each price in the bars on screen. The longest row is the point of control.',
    placement: 'overlay',
    custom: 'volumeProfile',
    params: [
      { key: 'rows', label: 'Rows', min: 8, max: 100, step: 1, default: 24 },
      { key: 'value', label: 'Value area %', min: 50, max: 95, step: 5, default: 70 },
    ],
    label: (p) => `VP ${n(p, 'rows', 24)}`,
    compute: () => [],
  },
  adx: {
    kind: 'adx',
    name: 'ADX and DMI',
    group: 'Trend',
    description:
      'Trend strength (ADX) and direction (+DI above −DI means buyers lead). Above 25 is often called trending.',
    placement: 'pane',
    params: [
      period(14, 200),
      { key: 'smooth', label: 'ADX smoothing', min: 1, max: 100, step: 1, default: 14 },
    ],
    guides: [25],
    label: (p) => `ADX ${n(p, 'period', 14)} ${n(p, 'smooth', 14)}`,
    compute: (bars, p, color) => {
      const d = dmi(bars, n(p, 'period', 14), n(p, 'smooth', 14))
      return [
        line('adx', 'ADX', color, d.adx),
        line('plus', '+DI', SECOND, d.plus, true),
        line('minus', '−DI', THIRD, d.minus, true),
      ]
    },
  },
  stochrsi: {
    kind: 'stochrsi',
    name: 'Stochastic RSI',
    group: 'Momentum',
    description: 'Where RSI sits within its own recent range, 0 to 100. Turns faster than RSI.',
    placement: 'pane',
    params: [
      { key: 'rsi', label: 'RSI length', min: 2, max: 100, step: 1, default: 14 },
      { key: 'period', label: 'Stoch length', min: 2, max: 100, step: 1, default: 14 },
      { key: 'k', label: '%K smoothing', min: 1, max: 20, step: 1, default: 3 },
      { key: 'd', label: '%D length', min: 1, max: 20, step: 1, default: 3 },
    ],
    guides: [20, 80],
    label: (p) =>
      `Stoch RSI ${n(p, 'rsi', 14)} ${n(p, 'period', 14)} ${n(p, 'k', 3)} ${n(p, 'd', 3)}`,
    compute: (bars, p, color) => {
      const s = stochRsi(
        closes(bars),
        n(p, 'rsi', 14),
        n(p, 'period', 14),
        n(p, 'k', 3),
        n(p, 'd', 3),
      )
      return [line('k', '%K', color, s.k), line('d', '%D', SECOND, s.d)]
    },
  },
  mfi: {
    kind: 'mfi',
    name: 'Money Flow Index',
    group: 'Volume',
    description: 'An RSI that weighs each move by its volume, 0 to 100.',
    placement: 'pane',
    params: [period(14, 200)],
    guides: [20, 80],
    label: (p) => `MFI ${n(p, 'period', 14)}`,
    compute: (bars, p, color) => [line('mfi', 'MFI', color, mfi(bars, n(p, 'period', 14)))],
  },
  willr: {
    kind: 'willr',
    name: 'Williams %R',
    group: 'Momentum',
    description: 'How far the close is below the recent high, 0 to −100.',
    placement: 'pane',
    params: [period(14, 200)],
    guides: [-20, -80],
    label: (p) => `%R ${n(p, 'period', 14)}`,
    compute: (bars, p, color) => [line('willr', '%R', color, williamsR(bars, n(p, 'period', 14)))],
  },
  roc: {
    kind: 'roc',
    name: 'Rate of change',
    group: 'Momentum',
    description: 'Percent change in the close from N bars ago.',
    placement: 'pane',
    params: [period(9, 200)],
    guides: [0],
    label: (p) => `ROC ${n(p, 'period', 9)}`,
    compute: (bars, p, color) => [line('roc', 'ROC', color, roc(closes(bars), n(p, 'period', 9)))],
  },
  aroon: {
    kind: 'aroon',
    name: 'Aroon',
    group: 'Trend',
    description: 'How recently the high (up) and the low (down) of the last N bars were made.',
    placement: 'pane',
    params: [period(14, 200)],
    guides: [50],
    label: (p) => `Aroon ${n(p, 'period', 14)}`,
    compute: (bars, p, color) => {
      const a = aroon(bars, n(p, 'period', 14))
      return [line('up', 'Up', color, a.up), line('down', 'Down', SECOND, a.down)]
    },
  },
  cmf: {
    kind: 'cmf',
    name: 'Chaikin Money Flow',
    group: 'Volume',
    description: 'Share of volume that closed in the upper half of its bar, from −1 to 1.',
    placement: 'pane',
    params: [period(20, 200)],
    guides: [0],
    label: (p) => `CMF ${n(p, 'period', 20)}`,
    compute: (bars, p, color) => [line('cmf', 'CMF', color, cmf(bars, n(p, 'period', 20)))],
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
