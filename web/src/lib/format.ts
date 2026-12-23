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
