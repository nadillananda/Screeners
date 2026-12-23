/**
 * Column ids, labels and widths. Plain data with no imports, so the store
 * and the layout code can use it without pulling in the cell components
 * (which import the store themselves).
 */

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
/** Wide enough for a change badge like "+139.42%" plus cell padding. */
export const DEFAULT_WIDTH = 'minmax(108px, 1fr)'

/** Columns the user may hide or move. Star and symbol always stay first. */
export const OPTIONAL_COLUMNS = Object.keys(COLUMN_HELP).filter((id) => id !== 'symbol')

/** Every column id in the default order: the star, then the columns above. */
export const ALL_COLUMN_IDS: readonly string[] = ['watch', ...Object.keys(COLUMN_HELP)]
