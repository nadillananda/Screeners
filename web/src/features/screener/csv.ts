import { exchangeName } from '../../lib/exchanges'
import type { Row } from '../../lib/protocol/Row'
import { COLUMN_HELP } from './columnMeta'

/** A CSV cell: quoted when it holds a comma, a quote or a line break. */
function cell(value: string): string {
  return /[",\n\r]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value
}

/**
 * The rows as CSV, with an exchange and a pair column first and then the
 * given columns. Numbers stay plain (no thousands separators, no percent
 * signs) so spreadsheets read them as numbers.
 */
export function toCsv(rows: readonly Row[], columnIds: readonly string[]): string {
  const ids = columnIds.filter((id) => id !== 'watch' && id !== 'symbol')
  const head = ['Exchange', 'Pair', ...ids.map((id) => COLUMN_HELP[id]?.label ?? id)]
  const lines = rows.map((row) => {
    const values = ids.map((id) => {
      const v = (row as unknown as Record<string, unknown>)[id]
      return v == null ? '' : String(v)
    })
    return [exchangeName(row.exchange), `${row.base}/${row.quote}`, ...values]
  })
  return [head, ...lines].map((line) => line.map(cell).join(',')).join('\r\n')
}

/** Saves `text` as a file in the browser's downloads. */
export function downloadText(text: string, filename: string, type = 'text/csv'): void {
  const url = URL.createObjectURL(new Blob([text], { type }))
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}
