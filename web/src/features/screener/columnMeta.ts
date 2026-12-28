/**
 * Column ids, labels and widths. Plain data with no imports, so the store
 * and the layout code can use it without pulling in the cell components
 * (which import the store themselves).
 */

/** Column groups, in the order the Columns menu lists them. */
export const COLUMN_GROUPS = [
  'Price and change',
  'Volume',
  'Momentum',
  'Trend',
  'Volatility',
  'Market cap',
  'Futures',
] as const
export type ColumnGroup = (typeof COLUMN_GROUPS)[number]

export interface ColumnInfo {
  label: string
  help: string
  group?: ColumnGroup
}

/**
 * Plain-language help shown on column headers and in the column menu, in
 * the default column order.
 */
export const COLUMN_HELP: Record<string, ColumnInfo> = {
  symbol: { label: 'Symbol', help: 'Coin and the asset it is priced in' },
  price: { label: 'Price', help: 'Last traded price', group: 'Price and change' },
  change_1h_pct: {
    label: 'Change 1h',
    help: 'Price change over the last hour, from 1-minute bars',
    group: 'Price and change',
  },
  change_4h_pct: {
    label: 'Change 4h',
    help: 'Price change over the last 4 hours, from 15-minute bars',
    group: 'Price and change',
  },
  change_24h_pct: {
    label: 'Change 24h',
    help: 'Price change over the last 24 hours',
    group: 'Price and change',
  },
  change_7d_pct: {
    label: 'Change 7d',
    help: 'Price change over the last 7 days, from 1-hour bars',
    group: 'Price and change',
  },
  change_30d_pct: {
    label: 'Change 30d',
    help: 'Price change over the last 30 days, from daily bars',
    group: 'Price and change',
  },
  price_gap_pct: {
    label: 'Gap %',
    help: "With one row per coin: the gap between the highest and lowest price among the coin's dollar pairs",
    group: 'Price and change',
  },
  quote_volume_24h: {
    label: 'Volume 24h',
    help: 'Amount traded in the last 24 hours, in the quote asset',
    group: 'Volume',
  },
  rel_volume: {
    label: 'Rel vol',
    help: 'Current bar volume compared with the average of the last 20 bars. 3 means three times normal',
    group: 'Volume',
  },
  buy_share_1h: {
    label: 'Buy share 1h',
    help: 'Share of the last hour of volume where the buyer took the ask. Above 50% means buyers pushed harder (Binance only)',
    group: 'Volume',
  },
  buy_share_24h: {
    label: 'Buy share 24h',
    help: 'Share of the last 24 hours of volume where the buyer took the ask (Binance only)',
    group: 'Volume',
  },
  market_cap_rank: {
    label: 'Rank',
    help: "The coin's rank by market cap (CoinGecko)",
    group: 'Market cap',
  },
  market_cap: {
    label: 'Market cap',
    help: 'Price times circulating supply, in US dollars (CoinGecko, every 10 minutes)',
    group: 'Market cap',
  },
  funding_8h_pct: {
    label: 'Funding 8h',
    help: 'Perpetual futures funding as an 8-hour rate, averaged over the futures exchanges. Positive means longs pay shorts',
    group: 'Futures',
  },
  open_interest_usd: {
    label: 'Open interest',
    help: 'Value of open futures positions in US dollars, added up over the futures exchanges',
    group: 'Futures',
  },
  oi_change_24h_pct: {
    label: 'OI chg 24h',
    help: 'Change in open interest over the last 24 hours',
    group: 'Futures',
  },
  rsi14_15m: {
    label: 'RSI 15m',
    help: 'RSI 14 on 15-minute bars, from 0 to 100. Under 30 is often called oversold, over 70 overbought',
    group: 'Momentum',
  },
  rsi14: {
    label: 'RSI 1h',
    help: 'RSI 14 on 1-hour bars, from 0 to 100. Under 30 is often called oversold, over 70 overbought',
    group: 'Momentum',
  },
  rsi14_4h: {
    label: 'RSI 4h',
    help: 'RSI 14 on 4-hour bars, from 0 to 100',
    group: 'Momentum',
  },
  rsi14_1d: {
    label: 'RSI 1d',
    help: 'RSI 14 on daily bars, from 0 to 100',
    group: 'Momentum',
  },
  ema20_dist_pct: {
    label: 'vs EMA 20',
    help: 'How far the price is above or below its 20-bar exponential average (1h bars)',
    group: 'Trend',
  },
  ema50_dist_pct: {
    label: 'vs EMA 50',
    help: 'How far the price is above or below its 50-bar exponential average (1h bars)',
    group: 'Trend',
  },
  ema50_1d_dist_pct: {
    label: 'vs EMA 50d',
    help: 'How far the price is above or below its 50-day exponential average',
    group: 'Trend',
  },
  ema200_1d_dist_pct: {
    label: 'vs EMA 200d',
    help: 'How far the price is above or below its 200-day exponential average',
    group: 'Trend',
  },
  atr14_pct: {
    label: 'ATR 14 %',
    help: 'Typical bar size as a percent of price. Higher means more volatile',
    group: 'Volatility',
  },
}

/**
 * Columns that start hidden, with the layout version that added them.
 * Layouts saved before that version get these hidden once, so people who
 * set up their columns are not surprised by new ones.
 */
export const ADDED_HIDDEN = [
  {
    v: 2,
    ids: [
      'change_4h_pct',
      'change_30d_pct',
      'buy_share_1h',
      'buy_share_24h',
      'rsi14_15m',
      'rsi14_1d',
      'ema50_1d_dist_pct',
      'ema200_1d_dist_pct',
    ],
  },
  { v: 3, ids: ['price_gap_pct', 'market_cap_rank'] },
  { v: 4, ids: ['funding_8h_pct', 'open_interest_usd', 'oi_change_24h_pct'] },
] as const
export const LAYOUT_VERSION = 4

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

/** Ids of the columns in `group`, in the default order. */
export function groupColumns(group: ColumnGroup): string[] {
  return Object.keys(COLUMN_HELP).filter((id) => COLUMN_HELP[id]?.group === group)
}
