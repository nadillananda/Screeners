const MISSING = '—'

const grouped = new Intl.NumberFormat('en-US', {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
})
const small = new Intl.NumberFormat('en-US', {
  maximumSignificantDigits: 4,
  minimumSignificantDigits: 4,
})
const compact = new Intl.NumberFormat('en-US', {
  notation: 'compact',
  maximumFractionDigits: 2,
})
const fixed2 = new Intl.NumberFormat('en-US', {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
})

/** Two decimals for normal prices, four significant digits below 1. */
export function formatPrice(value: number): string {
  if (!Number.isFinite(value)) return MISSING
  return Math.abs(value) >= 1 ? grouped.format(value) : small.format(value)
}

/** Signed percentage, e.g. `+3.25%`. */
export function formatPct(value: number | null): string {
  if (value === null || !Number.isFinite(value)) return MISSING
  const sign = value > 0 ? '+' : ''
  return `${sign}${fixed2.format(value)}%`
}

export function formatVolume(value: number): string {
  return Number.isFinite(value) ? compact.format(value) : MISSING
}

export function formatNumber(value: number | null): string {
  return value === null || !Number.isFinite(value) ? MISSING : fixed2.format(value)
}

/** -1, 0 or 1, for picking up/down colors. */
export function direction(value: number | null): -1 | 0 | 1 {
  if (value === null || value === 0 || !Number.isFinite(value)) return 0
  return value > 0 ? 1 : -1
}

/** `binance:BTC-USDT` to its parts. */
export function splitPair(id: string): { base: string; quote: string; exchange: string } {
  const [exchange = '', rest = ''] = id.split(':')
  const [base = rest, quote = ''] = rest.split('-')
  return { base, quote, exchange }
}

/** `BTC/USDT` for a pair id. */
export function pairLabel(id: string): string {
  const { base, quote } = splitPair(id)
  return quote ? `${base}/${quote}` : base
}

const relative = new Intl.RelativeTimeFormat('en', { numeric: 'auto' })

/** "just now", "5 minutes ago", "yesterday", then a date. */
export function timeAgo(iso: string, now: number = Date.now()): string {
  const then = Date.parse(iso)
  if (!Number.isFinite(then)) return ''
  const seconds = Math.round((then - now) / 1000)
  const abs = Math.abs(seconds)
  if (abs < 45) return 'just now'
  if (abs < 3600) return relative.format(Math.round(seconds / 60), 'minute')
  if (abs < 86_400) return relative.format(Math.round(seconds / 3600), 'hour')
  if (abs < 7 * 86_400) return relative.format(Math.round(seconds / 86_400), 'day')
  return new Date(then).toLocaleDateString('en', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  })
}
