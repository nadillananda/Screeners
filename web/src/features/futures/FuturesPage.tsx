import { useEffect, useMemo, useState } from 'react'
import { fetchFutures, fetchOpenInterest } from '../../lib/api'
import { formatFunding, formatPrice, formatShare, formatUsd, timeAgo } from '../../lib/format'
import type { FuturesBoard } from '../../lib/protocol/FuturesBoard'
import type { PerpStat } from '../../lib/protocol/PerpStat'
import type { PerpVenue } from '../../lib/protocol/PerpVenue'
import styles from '../market/Market.module.css'
import { Segmented } from '../market/MarketHeatmap'
import { Pct } from '../screener/cells'
import { type CoinLine, coinLines, linePath, per8h, untilText, VENUE_NAME, VENUES } from './board'
import f from './Futures.module.css'

type Tab = 'funding' | 'oi' | 'liquidations' | 'long_short'
const TABS: [Tab, string][] = [
  ['funding', 'Funding'],
  ['oi', 'Open interest'],
  ['liquidations', 'Liquidations'],
  ['long_short', 'Long/short'],
]
const SHOW = 100
const REFRESH_MS = 30_000

/** Funding, open interest, liquidations and long/short across futures exchanges. */
export function FuturesPage() {
  const [tab, setTab] = useState<Tab>('funding')
  const [search, setSearch] = useState('')
  const [board, setBoard] = useState<FuturesBoard | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [picked, setPicked] = useState<string | null>(null)

  useEffect(() => {
    const ac = new AbortController()
    const load = () =>
      fetchFutures(ac.signal)
        .then((b) => {
          setBoard(b)
          setError(null)
        })
        .catch((e: unknown) => {
          if (!ac.signal.aborted) setError(e instanceof Error ? e.message : String(e))
        })
    void load()
    const timer = setInterval(load, REFRESH_MS)
    return () => {
      clearInterval(timer)
      ac.abort()
    }
  }, [])

  const lines = useMemo(
    () => (board ? coinLines(board, search).slice(0, SHOW) : []),
    [board, search],
  )

  return (
    <div className={styles.page}>
      <div className={styles.head}>
        <h1 className={styles.title}>Futures</h1>
        <div className={styles.controls}>
          <Segmented label="Show" options={TABS} value={tab} onChange={(v) => setTab(v as Tab)} />
          <label className={styles.control}>
            <span className={styles.controlLabel}>Coin</span>
            <input
              type="search"
              className={f.search}
              value={search}
              placeholder="BTC"
              onChange={(e) => setSearch(e.target.value)}
              aria-label="Find a coin"
            />
          </label>
        </div>
      </div>
      {error && !board && <p className={styles.note}>Futures data is not available: {error}</p>}
      {!board && !error && <p className={styles.note}>Loading futures data…</p>}
      {board && <Sources board={board} />}
      {board && board.coins.length === 0 && (
        <p className={styles.note}>
          No futures exchange has answered yet. This page fills in within a minute of starting.
        </p>
      )}
      {board && board.coins.length > 0 && (
        <>
          {tab === 'funding' && <FundingTable lines={lines} />}
          {tab === 'oi' && (
            <>
              {picked && <OiHistory base={picked} onClose={() => setPicked(null)} />}
              <OiTable lines={lines} onPick={setPicked} picked={picked} />
            </>
          )}
          {tab === 'liquidations' && <Liquidations board={board} search={search} />}
          {tab === 'long_short' && <LongShortTable lines={lines} />}
        </>
      )}
    </div>
  )
}

function Sources({ board }: { board: FuturesBoard }) {
  return (
    <ul className={f.sources} aria-label="Sources">
      {board.sources.map((s) => (
        <li key={s.venue} data-ok={s.ok} title={s.error ?? undefined}>
          <strong>{VENUE_NAME[s.venue]}</strong>{' '}
          {s.ok
            ? `updated ${timeAgo(new Date(s.updated_at ?? board.updated_at).toISOString())}`
            : 'not reachable'}
          {!s.checked_live && <span className={f.tag}>not checked live</span>}
          {s.checked_live && !s.liquidations_checked_live && s.venue !== 'hyperliquid' && (
            <span className={f.tag}>liquidations not checked live</span>
          )}
        </li>
      ))}
      <li className={f.sourceNote}>
        Funding is shown as an 8-hour rate; point at a rate for how often it is paid and when next.
        Rates marked * come from Hyperliquid's copy of that exchange's rate, used when the exchange
        itself cannot be reached.
      </li>
    </ul>
  )
}

function venueHead() {
  return VENUES.map((v) => (
    <th key={v} scope="col">
      {VENUE_NAME[v]}
    </th>
  ))
}

function FundingTable({ lines }: { lines: CoinLine[] }) {
  return (
    <table className={f.table} aria-label="Funding by exchange, as an 8-hour rate">
      <thead>
        <tr>
          <th scope="col">Coin</th>
          <th scope="col">Average</th>
          {venueHead()}
        </tr>
      </thead>
      <tbody>
        {lines.map(({ coin, byVenue }) => (
          <tr key={coin.base}>
            <th scope="row">{coin.base}</th>
            <td data-sign={Math.sign(coin.funding_8h_pct ?? 0)}>
              {formatFunding(coin.funding_8h_pct)}
            </td>
            {VENUES.map((v) => {
              const s = byVenue[v]
              const rate = per8h(s)
              return (
                <td key={v} data-sign={Math.sign(rate ?? 0)} title={fundingTitle(s)}>
                  {formatFunding(rate)}
                  {s?.relayed ? '*' : ''}
                </td>
              )
            })}
          </tr>
        ))}
      </tbody>
    </table>
  )
}

function fundingTitle(s: PerpStat | undefined): string | undefined {
  const f = s?.funding
  if (!f) return undefined
  const parts = [`Paid every ${f.interval_hours}h, ${formatFunding(f.rate * 100)} each time`]
  if (f.next_at) parts.push(`next ${untilText(f.next_at - Date.now())}`)
  if (s.relayed) parts.push("from Hyperliquid's copy")
  return parts.join('; ')
}

function OiTable({
  lines,
  onPick,
  picked,
}: {
  lines: CoinLine[]
  onPick: (b: string) => void
  picked: string | null
}) {
  return (
    <table className={f.table} aria-label="Open interest by exchange">
      <thead>
        <tr>
          <th scope="col">Coin</th>
          <th scope="col">Total</th>
          <th scope="col">Chg 1h</th>
          <th scope="col">Chg 4h</th>
          <th scope="col">Chg 24h</th>
          {venueHead()}
        </tr>
      </thead>
      <tbody>
        {lines.map(({ coin, byVenue }) => (
          <tr key={coin.base} aria-current={picked === coin.base}>
            <th scope="row">
              <button
                type="button"
                className={f.linkish}
                onClick={() => onPick(coin.base)}
                title="Show history"
              >
                {coin.base}
              </button>
            </th>
            <td>{formatUsd(coin.open_interest_usd)}</td>
            <td>
              <Pct value={coin.oi_change_1h_pct} />
            </td>
            <td>
              <Pct value={coin.oi_change_4h_pct} />
            </td>
            <td>
              <Pct value={coin.oi_change_24h_pct} />
            </td>
            {VENUES.map((v) => {
              const oi = byVenue[v]?.open_interest_usd ?? null
              const share =
                oi && coin.open_interest_usd ? (oi / coin.open_interest_usd) * 100 : null
              return (
                <td
                  key={v}
                  title={share == null ? undefined : `${formatShare(share)} of the total`}
                >
                  {formatUsd(oi)}
                </td>
              )
            })}
          </tr>
        ))}
      </tbody>
    </table>
  )
}

function OiHistory({ base, onClose }: { base: string; onClose: () => void }) {
  const [days, setDays] = useState('7')
  const [points, setPoints] = useState<[number, number][] | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    const ac = new AbortController()
    setPoints(null)
    setError(null)
    fetchOpenInterest(base, Number(days), ac.signal)
      .then((h) => setPoints(h.points))
      .catch((e: unknown) => {
        if (!ac.signal.aborted) setError(e instanceof Error ? e.message : String(e))
      })
    return () => ac.abort()
  }, [base, days])
  const w = 640
  const h = 140
  const first = points?.[0]
  const last = points?.at(-1)
  const values = points?.map((p) => p[1]) ?? []
  return (
    <section className={f.history} aria-label={`${base} open interest history`}>
      <div className={styles.head}>
        <h2 className={f.historyTitle}>{base} open interest</h2>
        <div className={styles.controls}>
          <Segmented
            label="Days"
            options={[
              ['1', '1d'],
              ['7', '7d'],
              ['30', '30d'],
            ]}
            value={days}
            onChange={setDays}
          />
          <button type="button" className={f.close} onClick={onClose}>
            Close
          </button>
        </div>
      </div>
      {error && <p className={styles.note}>History is not available: {error}</p>}
      {!error && points && points.length < 2 && (
        <p className={styles.note}>Not enough history yet. A sample is stored every 5 minutes.</p>
      )}
      {points && points.length >= 2 && first && last && (
        <>
          <svg
            className={f.chart}
            viewBox={`0 0 ${w} ${h}`}
            preserveAspectRatio="none"
            role="img"
            aria-label={`Open interest from ${formatUsd(first[1])} to ${formatUsd(last[1])}`}
          >
            <path d={linePath(points, w, h)} />
          </svg>
          <p className={styles.note}>
            {new Date(first[0]).toLocaleString()} to {new Date(last[0]).toLocaleString()}: low{' '}
            {formatUsd(Math.min(...values))}, high {formatUsd(Math.max(...values))}, now{' '}
            {formatUsd(last[1])}.
          </p>
        </>
      )}
    </section>
  )
}

function Liquidations({ board, search }: { board: FuturesBoard; search: string }) {
  const q = search.trim().toUpperCase()
  const totals = board.liquidation_totals.filter((t) => !q || t.base.includes(q)).slice(0, 30)
  const recent = board.liquidations.filter((l) => !q || l.base.includes(q)).slice(0, 100)
  const streaming = board.sources.filter((s) => s.liquidations).map((s) => VENUE_NAME[s.venue])
  return (
    <>
      <p className={styles.note}>
        {streaming.length > 0
          ? `Liquidations from ${streaming.join(', ')}, kept for 24 hours since the server started.`
          : 'No liquidation stream is connected. Binance, Bybit and OKX send them; Hyperliquid has no public stream.'}
      </p>
      {totals.length > 0 && (
        <table className={f.table} aria-label="Liquidations by coin">
          <thead>
            <tr>
              <th scope="col">Coin</th>
              <th scope="col">Longs 1h</th>
              <th scope="col">Shorts 1h</th>
              <th scope="col">Longs 4h</th>
              <th scope="col">Shorts 4h</th>
              <th scope="col">Longs 24h</th>
              <th scope="col">Shorts 24h</th>
            </tr>
          </thead>
          <tbody>
            {totals.map((t) => (
              <tr key={t.base}>
                <th scope="row">{t.base}</th>
                <td>{formatUsd(t.long_1h)}</td>
                <td>{formatUsd(t.short_1h)}</td>
                <td>{formatUsd(t.long_4h)}</td>
                <td>{formatUsd(t.short_4h)}</td>
                <td>{formatUsd(t.long_24h)}</td>
                <td>{formatUsd(t.short_24h)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {recent.length > 0 && (
        <table className={f.table} aria-label="Latest liquidations, newest first">
          <thead>
            <tr>
              <th scope="col">Time</th>
              <th scope="col">Coin</th>
              <th scope="col">Exchange</th>
              <th scope="col">Closed</th>
              <th scope="col">Price</th>
              <th scope="col">Value</th>
            </tr>
          </thead>
          <tbody>
            {recent.map((l, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: liquidations have no id
              <tr key={`${l.at}-${i}`}>
                <td>{new Date(l.at).toLocaleTimeString([], { hour12: false })}</td>
                <th scope="row">{l.base}</th>
                <td>{VENUE_NAME[l.venue]}</td>
                <td data-sign={l.side === 'long' ? -1 : 1}>
                  {l.side === 'long' ? 'Long' : 'Short'}
                </td>
                <td>{formatPrice(l.price)}</td>
                <td>{formatUsd(l.usd)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  )
}

function LongShortTable({ lines }: { lines: CoinLine[] }) {
  const venues: PerpVenue[] = ['binance', 'bybit', 'okx']
  const shown = lines.filter((l) => Object.keys(l.longShort).length > 0)
  if (shown.length === 0) {
    return (
      <p className={styles.note}>
        No long/short numbers yet. Binance, Bybit and OKX publish them for their top coins every 5
        minutes; Hyperliquid does not.
      </p>
    )
  }
  return (
    <table className={f.table} aria-label="Share of accounts long, by exchange">
      <thead>
        <tr>
          <th scope="col">Coin</th>
          {venues.map((v) => (
            <th key={v} scope="col">
              {VENUE_NAME[v]}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {shown.map(({ coin, longShort }) => (
          <tr key={coin.base}>
            <th scope="row">{coin.base}</th>
            {venues.map((v) => {
              const pct = longShort[v]?.long_pct ?? null
              return (
                <td key={v}>
                  {pct == null ? (
                    '—'
                  ) : (
                    <span
                      className={f.ratio}
                      style={{ '--long': `${pct}%` } as React.CSSProperties}
                    >
                      {formatShare(pct)} long
                    </span>
                  )}
                </td>
              )
            })}
          </tr>
        ))}
      </tbody>
    </table>
  )
}
