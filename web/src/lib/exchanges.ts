import type { Exchange } from './protocol/Exchange'

export const EXCHANGE_NAMES: Record<Exchange, string> = {
  binance: 'Binance',
  okx: 'OKX',
  bybit: 'Bybit',
  kraken: 'Kraken',
  coinbase: 'Coinbase',
}

export function exchangeName(exchange: Exchange): string {
  return EXCHANGE_NAMES[exchange] ?? exchange
}
