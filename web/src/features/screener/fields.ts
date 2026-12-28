import { formatVolume } from '../../lib/format'
import type { Condition } from '../../lib/protocol/Condition'
import type { Field } from '../../lib/protocol/Field'
import type { Rule } from '../../lib/protocol/Rule'
import type { Screen } from '../../lib/protocol/Screen'

export interface FieldInfo {
  field: Field
  label: string
}

/** Every filterable field, in the order the UI lists them. */
export const FIELDS: readonly FieldInfo[] = [
  { field: 'price', label: 'Price' },
  { field: 'change_24h_pct', label: 'Change 24h %' },
  { field: 'quote_volume_24h', label: 'Volume 24h' },
  { field: 'rsi14', label: 'RSI 14' },
  { field: 'ema20_dist_pct', label: 'EMA 20 distance %' },
  { field: 'ema50_dist_pct', label: 'EMA 50 distance %' },
  { field: 'atr14_pct', label: 'ATR 14 %' },
  { field: 'rel_volume', label: 'Relative volume' },
]

const FIELD_SET = new Set<string>(FIELDS.map((f) => f.field))

export function isField(id: string): id is Field {
  return FIELD_SET.has(id)
}

export function fieldLabel(field: Field): string {
  return FIELDS.find((f) => f.field === field)?.label ?? field
}

export type Op = Rule['op']

export const OPS: readonly { op: Op; label: string }[] = [
  { op: 'gt', label: '>' },
  { op: 'gte', label: '≥' },
  { op: 'lt', label: '<' },
  { op: 'lte', label: '≤' },
  { op: 'between', label: 'between' },
]

/** Builds a rule from form input, or returns null if the input is not usable. */
export function makeRule(op: Op, a: string, b = ''): Rule | null {
  const x = Number.parseFloat(a)
  if (!Number.isFinite(x)) return null
  if (op !== 'between') return { op, value: x }
  const y = Number.parseFloat(b)
  if (!Number.isFinite(y)) return null
  return { op, min: Math.min(x, y), max: Math.max(x, y) }
}

/** Big thresholds read better as `1M` than `1000000`. */
function showValue(value: number): string {
  return Math.abs(value) >= 10_000 ? formatVolume(value) : String(value)
}

export function describeCondition({ field, rule }: Condition): string {
  const name = fieldLabel(field)
  if (rule.op === 'between') return `${name} ${showValue(rule.min)} to ${showValue(rule.max)}`
  const symbol = OPS.find((o) => o.op === rule.op)?.label ?? rule.op
  return `${name} ${symbol} ${showValue(rule.value)}`
}

/** Shown before presets load, and if they fail to load. */
export const DEFAULT_SCREEN: Screen = {
  conditions: [{ field: 'quote_volume_24h', rule: { op: 'gt', value: 1_000_000 } }],
  quotes: [],
  ids: [],
  exchanges: [],
  sort: { field: 'change_24h_pct', dir: 'desc' },
  limit: 100,
  hide_stables: true,
  columns: [],
}

/** Rows per "Show more" step, and the most one screen can show. */
export const PAGE_ROWS = 100
export const MAX_ROWS = 1000

export const MAX_CONDITIONS = 20
