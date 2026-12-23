import { createColumnHelper, tableFeatures } from '@tanstack/react-table'
import { formatNumber, formatPrice, formatVolume } from '../../lib/format'
import type { Row } from '../../lib/protocol/Row'
import { Flash, PairName, Pct } from './cells'

/**
 * Sorting and filtering happen on the server, so the table only needs the
 * core features. Column ids match `Field` names, which is how the header
 * knows what to sort by.
 */
export const features = tableFeatures({})

const helper = createColumnHelper<typeof features, Row>()

export const columns = helper.columns([
  helper.accessor('base', {
    id: 'symbol',
    header: 'Symbol',
    cell: (info) => <PairName row={info.row.original} />,
  }),
  helper.accessor('price', {
    header: 'Price',
    cell: (info) => <Flash value={info.getValue()}>{formatPrice(info.getValue())}</Flash>,
  }),
  helper.accessor('change_24h_pct', {
    header: 'Chg 24h',
    cell: (info) => <Pct value={info.getValue()} />,
  }),
  helper.accessor('quote_volume_24h', {
    header: 'Vol 24h',
    cell: (info) => formatVolume(info.getValue()),
  }),
  helper.accessor('rsi14', {
    header: 'RSI 14',
    cell: (info) => formatNumber(info.getValue()),
  }),
  helper.accessor('ema20_dist_pct', {
    header: 'vs EMA 20',
    cell: (info) => <Pct value={info.getValue()} />,
  }),
  helper.accessor('ema50_dist_pct', {
    header: 'vs EMA 50',
    cell: (info) => <Pct value={info.getValue()} />,
  }),
  helper.accessor('atr14_pct', {
    header: 'ATR 14 %',
    cell: (info) => formatNumber(info.getValue()),
  }),
  helper.accessor('rel_volume', {
    header: 'Rel vol',
    cell: (info) => formatNumber(info.getValue()),
  }),
])
