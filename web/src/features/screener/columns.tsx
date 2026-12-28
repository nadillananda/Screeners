import { createColumnHelper, tableFeatures } from '@tanstack/react-table'
import { formatNumber, formatPrice, formatVolume } from '../../lib/format'
import type { Row } from '../../lib/protocol/Row'
import { Flash, PairName, Pct, WatchStar } from './cells'
import { ALL_COLUMN_IDS } from './columnMeta'

/**
 * Sorting and filtering happen on the server, so the table only needs the
 * core features. Column ids match `Field` names, which is how the header
 * knows what to sort by. Every column sets `id` itself: accessor columns
 * would otherwise only get one when the table is built, and the layout code
 * needs it from the definition.
 */
export const features = tableFeatures({})

const helper = createColumnHelper<typeof features, Row>()

export const columns = helper.columns([
  helper.display({
    id: 'watch',
    header: '',
    cell: (info) => <WatchStar id={info.row.original.id} base={info.row.original.base} />,
  }),
  helper.accessor('base', {
    id: 'symbol',
    header: 'Symbol',
    cell: (info) => <PairName row={info.row.original} />,
  }),
  helper.accessor('price', {
    id: 'price',
    header: 'Price',
    cell: (info) => (
      <Flash value={info.getValue()}>
        {formatPrice(info.getValue(), info.row.original.price_decimals)}
      </Flash>
    ),
  }),
  helper.accessor('change_24h_pct', {
    id: 'change_24h_pct',
    header: 'Chg 24h',
    cell: (info) => <Pct value={info.getValue()} heat />,
  }),
  helper.accessor('quote_volume_24h', {
    id: 'quote_volume_24h',
    header: 'Vol 24h',
    cell: (info) => formatVolume(info.getValue()),
  }),
  helper.accessor('rsi14', {
    id: 'rsi14',
    header: 'RSI 14',
    cell: (info) => formatNumber(info.getValue()),
  }),
  helper.accessor('ema20_dist_pct', {
    id: 'ema20_dist_pct',
    header: 'vs EMA 20',
    cell: (info) => <Pct value={info.getValue()} />,
  }),
  helper.accessor('ema50_dist_pct', {
    id: 'ema50_dist_pct',
    header: 'vs EMA 50',
    cell: (info) => <Pct value={info.getValue()} />,
  }),
  helper.accessor('atr14_pct', {
    id: 'atr14_pct',
    header: 'ATR 14 %',
    cell: (info) => formatNumber(info.getValue()),
  }),
  helper.accessor('rel_volume', {
    id: 'rel_volume',
    header: 'Rel vol',
    cell: (info) => formatNumber(info.getValue()),
  }),
])

// The layout code orders columns by ALL_COLUMN_IDS; a column missing there
// would never show. Cheap to check while developing.
if (import.meta.env.DEV && columns.map((c) => c.id).join() !== ALL_COLUMN_IDS.join()) {
  console.error('columns.tsx and columnMeta.ts list different column ids')
}
