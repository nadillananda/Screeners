import { createColumnHelper, tableFeatures } from '@tanstack/react-table'
import { formatNumber, formatPrice, formatVolume } from '../../lib/format'
import type { Row } from '../../lib/protocol/Row'
import { Flash, PairName, Pct, WatchStar } from './cells'

/**
 * Sorting and filtering happen on the server, so the table only needs the
 * core features. Column ids match `Field` names, which is how the header
 * knows what to sort by.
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
    header: 'Price',
    cell: (info) => <Flash value={info.getValue()}>{formatPrice(info.getValue())}</Flash>,
  }),
  helper.accessor('change_24h_pct', {
    header: 'Chg 24h',
    cell: (info) => <Pct value={info.getValue()} heat />,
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

/** Plain-language help shown on column headers and in the column menu. */
export const COLUMN_HELP: Record<string, { label: string; help: string }> = {
  symbol: { label: 'Symbol', help: 'Coin and the asset it is priced in' },
  price: { label: 'Price', help: 'Last traded price' },
  change_24h_pct: { label: 'Change 24h', help: 'Price change over the last 24 hours' },
  quote_volume_24h: {
    label: 'Volume 24h',
    help: 'Amount traded in the last 24 hours, in the quote asset',
  },
  rsi14: {
    label: 'RSI 14',
    help: 'Momentum from 0 to 100 on the indicator timeframe. Under 30 is often called oversold, over 70 overbought',
  },
  ema20_dist_pct: {
    label: 'vs EMA 20',
    help: 'How far the price is above or below its 20-bar exponential average',
  },
  ema50_dist_pct: {
    label: 'vs EMA 50',
    help: 'How far the price is above or below its 50-bar exponential average',
  },
  atr14_pct: {
    label: 'ATR 14 %',
    help: 'Typical bar size as a percent of price. Higher means more volatile',
  },
  rel_volume: {
    label: 'Rel vol',
    help: 'Current bar volume compared with the average of the last 20 bars. 3 means three times normal',
  },
}

/** Grid track per column; anything not listed gets the default. */
export const COLUMN_WIDTH: Record<string, string> = {
  watch: '36px',
  symbol: 'minmax(124px, 1.3fr)',
}
export const DEFAULT_WIDTH = 'minmax(84px, 1fr)'

/** Columns the user may hide. Star and symbol always stay. */
export const OPTIONAL_COLUMNS = Object.keys(COLUMN_HELP).filter((id) => id !== 'symbol')
