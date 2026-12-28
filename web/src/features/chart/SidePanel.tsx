import { useEffect, useMemo, useState } from 'react'
import { type CoinDetails, fetchCoin } from '../../lib/api'
import { exchangeName } from '../../lib/exchanges'
import { formatPct, formatPrice, formatUsd, formatVolume, splitPair } from '../../lib/format'
import type { Exchange } from '../../lib/protocol/Exchange'
import type { OrderBook } from '../../lib/protocol/OrderBook'
import type { TradePrint } from '../../lib/protocol/TradePrint'
import { stream } from '../../lib/stream'
import styles from './Chart.module.css'
import { SymbolPanel } from './SymbolPanel'

type Tab = 'coins' | 'markets' | 'book' | 'trades'
const TABS: { id: Tab; label: string }[] = [
  { id: 'coins', label: 'Coins' },
  { id: 'markets', label: 'Markets' },
  { id: 'book', label: 'Book' },
  { id: 'trades', label: 'Trades' },
]
const SIZES = [10_000, 50_000, 100_000, 500_000, 1_000_000]
const KEEP_TRADES = 100
const BOOK_ROWS = 12

/** The chart's side panel: coins, this coin's markets, its order book and large trades. */
export function SidePanel({
  pairId,
  decimals,
  onOpen,
}: {
  pairId: string
  decimals: number | null
  onOpen: (id: string) => void
}) {
  const [tab, setTab] = useState<Tab>('coins')
  const [minQuote, setMinQuote] = useState(50_000)
  const { exchange } = splitPair(pairId)
  const live = exchange === 'binance'

  // Only the open tab's feed runs.
  useEffect(() => {
    const on = live && (tab === 'book' || tab === 'trades')
    stream.watchDepth(on ? pairId : null, {
      book: tab === 'book',
      trades: tab === 'trades',
      minQuote,
    })
  }, [pairId, tab, minQuote, live])
  useEffect(() => () => stream.watchDepth(null, { book: false, trades: false, minQuote: 0 }), [])

  return (
    <aside className={styles.panel} aria-label="Side panel">
      <div role="tablist" aria-label="Side panel" className={styles.panelTabs}>
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            className={styles.panelTab}
            id={`side-${t.id}`}
            aria-selected={tab === t.id}
            aria-controls={`side-${t.id}-panel`}
            tabIndex={tab === t.id ? 0 : -1}
            onClick={() => setTab(t.id)}
            onKeyDown={(e) => {
              if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return
              const i = TABS.findIndex((x) => x.id === tab)
              const next = TABS[(i + (e.key === 'ArrowRight' ? 1 : TABS.length - 1)) % TABS.length]
              if (next) {
                setTab(next.id)
                document.getElementById(`side-${next.id}`)?.focus()
              }
            }}
          >
            {t.label}
          </button>
        ))}
      </div>
      <div
        role="tabpanel"
        id={`side-${tab}-panel`}
        aria-labelledby={`side-${tab}`}
        className={styles.panelBody}
      >
        {tab === 'coins' && <SymbolPanel current={pairId} onOpen={onOpen} />}
        {tab === 'markets' && <MarketsPanel pairId={pairId} onOpen={onOpen} />}
        {tab !== 'coins' && tab !== 'markets' && !live && (
          <p className={styles.panelNote}>
            The live order book and trades only work for Binance pairs so far.
          </p>
        )}
        {tab === 'book' && live && <BookPanel pairId={pairId} decimals={decimals} />}
        {tab === 'trades' && live && (
          <TradesPanel
            pairId={pairId}
            decimals={decimals}
            minQuote={minQuote}
            onMinQuote={setMinQuote}
          />
        )}
      </div>
    </aside>
  )
}

/** Every pair of this coin we track, with each price's gap from the middle one. */
function MarketsPanel({ pairId, onOpen }: { pairId: string; onOpen: (id: string) => void }) {
  const { base } = splitPair(pairId)
  const [data, setData] = useState<CoinDetails | null>(null)
  useEffect(() => {
    const ac = new AbortController()
    const load = () =>
      fetchCoin(base, ac.signal)
        .then(setData)
        .catch(() => {})
    void load()
    const timer = setInterval(load, 5000)
    return () => {
      clearInterval(timer)
      ac.abort()
    }
  }, [base])
  const median = useMemo(() => {
    const prices = (data?.markets ?? [])
      .filter((m) => ['USDT', 'USDC', 'USD', 'FDUSD'].includes(m.quote) && !m.stale)
      .map((m) => m.price)
      .sort((a, b) => a - b)
    if (prices.length === 0) return null
    const mid = Math.floor(prices.length / 2)
    return prices.length % 2
      ? (prices[mid] ?? null)
      : ((prices[mid - 1] ?? 0) + (prices[mid] ?? 0)) / 2
  }, [data])
  if (!data) return <p className={styles.panelNote}>Loading markets…</p>
  return (
    <>
      <p className={styles.panelNote}>
        {data.markets.length} {data.markets.length === 1 ? 'market' : 'markets'} for {base}
        {data.coin ? `, market cap ${formatUsd(data.coin.market_cap)}` : ''}. Gap is from the middle
        dollar price.
      </p>
      <table className={styles.sideTable}>
        <thead>
          <tr>
            <th scope="col">Pair</th>
            <th scope="col">Price</th>
            <th scope="col">Vol 24h</th>
            <th scope="col">Gap</th>
          </tr>
        </thead>
        <tbody>
          {data.markets.map((m) => {
            const dollar = ['USDT', 'USDC', 'USD', 'FDUSD'].includes(m.quote)
            const gap = median && dollar ? ((m.price - median) / median) * 100 : null
            return (
              <tr key={m.id} aria-current={m.id === pairId}>
                <th scope="row">
                  <button type="button" className={styles.linkish} onClick={() => onOpen(m.id)}>
                    {m.base}/{m.quote}
                  </button>
                  <span className={styles.panelExchange}>
                    {exchangeName(m.exchange as Exchange)}
                  </span>
                </th>
                <td>{formatPrice(m.price, m.price_decimals)}</td>
                <td>{formatVolume(m.quote_volume_24h)}</td>
                <td>{gap == null ? '—' : `${gap >= 0 ? '+' : ''}${gap.toFixed(3)}%`}</td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </>
  )
}

function BookPanel({ pairId, decimals }: { pairId: string; decimals: number | null }) {
  const [book, setBook] = useState<OrderBook | null>(null)
  useEffect(() => {
    setBook(null)
    return stream.on('book', (e) => {
      if (e.pairId === pairId) setBook(e.book)
    })
  }, [pairId])
  if (!book) return <p className={styles.panelNote}>Connecting to the order book…</p>
  const bids = book.bids.slice(0, BOOK_ROWS)
  const asks = book.asks.slice(0, BOOK_ROWS)
  const cum = (side: number[][]) => {
    const out: number[] = []
    let total = 0
    for (const [, q] of side) {
      total += q ?? 0
      out.push(total)
    }
    return out
  }
  const bidCum = cum(bids)
  const askCum = cum(asks)
  const max = Math.max(bidCum.at(-1) ?? 0, askCum.at(-1) ?? 0) || 1
  const bestBid = bids[0]?.[0]
  const bestAsk = asks[0]?.[0]
  const spread = bestBid && bestAsk ? bestAsk - bestBid : null
  const row = (p: number, q: number, total: number, side: 'bid' | 'ask') => (
    <tr key={`${side}${p}`} className={styles.bookRow} data-side={side}>
      <td style={{ '--depth': `${(total / max) * 100}%` } as React.CSSProperties}>
        {formatPrice(p, decimals)}
      </td>
      <td>{q.toFixed(4)}</td>
      <td>{formatVolume(p * q)}</td>
    </tr>
  )
  return (
    <>
      <DepthChart
        bids={bidCum.map((c, i) => [bids[i]?.[0] ?? 0, c])}
        asks={askCum.map((c, i) => [asks[i]?.[0] ?? 0, c])}
      />
      <table className={styles.sideTable} aria-label="Order book, best prices next to the spread">
        <thead>
          <tr>
            <th scope="col">Price</th>
            <th scope="col">Size</th>
            <th scope="col">Value</th>
          </tr>
        </thead>
        <tbody>
          {asks
            .map(([p = 0, q = 0], i) => ({ p, q, t: askCum[i] ?? 0 }))
            .reverse()
            .map((l) => row(l.p, l.q, l.t, 'ask'))}
          <tr>
            <td colSpan={3} className={styles.spreadCell}>
              Spread {spread == null ? '—' : formatPrice(spread, decimals)}
              {spread != null && bestBid
                ? ` (${formatPct((spread / bestBid) * 100).replace('+', '')})`
                : ''}
            </td>
          </tr>
          {bids.map(([p = 0, q = 0], i) => row(p, q, bidCum[i] ?? 0, 'bid'))}
        </tbody>
      </table>
    </>
  )
}

/** Cumulative size by price: bids rise to the left, asks to the right. */
function DepthChart({ bids, asks }: { bids: number[][]; asks: number[][] }) {
  const w = 240
  const h = 70
  const prices = [...bids, ...asks].map((l) => l[0] ?? 0)
  const lo = Math.min(...prices)
  const hi = Math.max(...prices)
  const top = Math.max(bids.at(-1)?.[1] ?? 0, asks.at(-1)?.[1] ?? 0) || 1
  const x = (p: number) => (hi > lo ? ((p - lo) / (hi - lo)) * w : w / 2)
  const y = (c: number) => h - (c / top) * (h - 4)
  const area = (side: number[][]) =>
    side.length === 0
      ? ''
      : `M${x(side[0]?.[0] ?? 0)},${h} ${side.map(([p = 0, c = 0]) => `L${x(p)},${y(c)}`).join(' ')} L${x(side.at(-1)?.[0] ?? 0)},${h} Z`
  return (
    <svg
      className={styles.depthChart}
      viewBox={`0 0 ${w} ${h}`}
      role="img"
      aria-label="Depth chart: total size waiting at each price"
    >
      <path d={area(bids)} className={styles.depthBid} />
      <path d={area(asks)} className={styles.depthAsk} />
    </svg>
  )
}

function TradesPanel({
  pairId,
  decimals,
  minQuote,
  onMinQuote,
}: {
  pairId: string
  decimals: number | null
  minQuote: number
  onMinQuote: (v: number) => void
}) {
  const [trades, setTrades] = useState<TradePrint[]>([])
  useEffect(() => {
    setTrades([])
    return stream.on('trades', (e) => {
      if (e.pairId !== pairId) return
      setTrades((old) => [...[...e.trades].reverse(), ...old].slice(0, KEEP_TRADES))
    })
  }, [pairId])
  const { quote } = splitPair(pairId)
  return (
    <>
      <label className={styles.panelNote}>
        Trades of at least{' '}
        <select
          value={minQuote}
          onChange={(e) => {
            setTrades([])
            onMinQuote(Number(e.target.value))
          }}
        >
          {SIZES.map((s) => (
            <option key={s} value={s}>
              {formatVolume(s)} {quote}
            </option>
          ))}
        </select>
      </label>
      {trades.length === 0 ? (
        <p className={styles.panelNote}>Waiting for a trade that size…</p>
      ) : (
        <table className={styles.sideTable} aria-label="Large trades, newest first">
          <thead>
            <tr>
              <th scope="col">Time</th>
              <th scope="col">Side</th>
              <th scope="col">Price</th>
              <th scope="col">Value</th>
            </tr>
          </thead>
          <tbody>
            {trades.map((t, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: trades have no id; the list only grows at the top
              <tr key={`${t.at}-${i}`}>
                <td>{new Date(t.at).toLocaleTimeString([], { hour12: false })}</td>
                <td className={t.sell ? styles.down : styles.up}>{t.sell ? 'Sell' : 'Buy'}</td>
                <td>{formatPrice(t.price, decimals)}</td>
                <td>{formatVolume(t.price * t.qty)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  )
}
