import { useMemo, useRef, useState } from 'react'
import { formatNumber, formatPct } from '../../lib/format'
import type { Field } from '../../lib/protocol/Field'
import type { Row } from '../../lib/protocol/Row'
import type { Screen } from '../../lib/protocol/Screen'
import { hrefFor, navigate } from '../../lib/router'
import { useScreenerStore } from '../screener/store'
import styles from './Market.module.css'
import { Segmented } from './MarketHeatmap'
import { usePageScreen, useSize } from './usePageScreen'

type RsiField = 'rsi14_15m' | 'rsi14' | 'rsi14_4h' | 'rsi14_1d'

const TIMEFRAMES: { field: RsiField; label: string }[] = [
  { field: 'rsi14_15m', label: '15m' },
  { field: 'rsi14', label: '1h' },
  { field: 'rsi14_4h', label: '4h' },
  { field: 'rsi14_1d', label: '1d' },
]
const COUNTS = [50, 100]
const COLUMNS: Field[] = ['rsi14_15m', 'rsi14', 'rsi14_4h', 'rsi14_1d']

/** RSI zones, top to bottom. */
const ZONES: { min: number; max: number; name: string; tone: string }[] = [
  { min: 70, max: 100, name: 'Overbought', tone: 'hot' },
  { min: 60, max: 70, name: 'Strong', tone: 'warm' },
  { min: 40, max: 60, name: 'Neutral', tone: 'flat' },
  { min: 30, max: 40, name: 'Weak', tone: 'cool' },
  { min: 0, max: 30, name: 'Oversold', tone: 'cold' },
]

export function zoneOf(rsi: number): (typeof ZONES)[number] {
  return ZONES.find((z) => rsi >= z.min) ?? (ZONES[ZONES.length - 1] as (typeof ZONES)[number])
}

const PAD = { top: 12, right: 12, bottom: 18, left: 34 }

/** The busiest coins placed by RSI, with a table of RSI on every timeframe. */
export function RsiMap() {
  const [tf, setTf] = useState<RsiField>('rsi14_4h')
  const [count, setCount] = useState(100)
  const screen = useMemo<Screen>(
    () => ({
      conditions: [{ field: 'quote_volume_24h', rule: { op: 'gt', value: 1_000_000 } }],
      quotes: [],
      ids: [],
      exchanges: [],
      sort: { field: 'quote_volume_24h', dir: 'desc' },
      limit: count,
      hide_stables: true,
      group_by_coin: true,
      columns: COLUMNS,
    }),
    [count],
  )
  usePageScreen(screen)
  const rows = useScreenerStore((s) => s.rows)
  const label = TIMEFRAMES.find((t) => t.field === tf)?.label ?? tf
  const placed = rows.filter((r) => r[tf] != null)
  const counts = ZONES.map((z) => placed.filter((r) => zoneOf(r[tf] ?? 50) === z).length)

  return (
    <div className={styles.page}>
      <div className={styles.head}>
        <h1 className={styles.title}>RSI map</h1>
        <div className={styles.controls}>
          <Segmented
            label="RSI 14 on"
            options={TIMEFRAMES.map((t) => [t.field, t.label])}
            value={tf}
            onChange={(v) => setTf(v as RsiField)}
          />
          <Segmented
            label="Coins"
            options={COUNTS.map((n) => [String(n), String(n)])}
            value={String(count)}
            onChange={(v) => setCount(Number(v))}
          />
        </div>
      </div>
      <p className={styles.summary}>
        {ZONES.map((z, i) => (
          <span key={z.name} className={styles.zoneTag} data-tone={z.tone}>
            {z.name} {counts[i]}
          </span>
        ))}
      </p>
      <Scatter rows={placed} field={tf} label={label} />
      <RsiTable rows={rows} />
      <p className={styles.note}>
        The {count} busiest coins by 24h volume, one row per coin, stablecoins left out. RSI 14 uses
        the live price as the close of the bar still open.
      </p>
    </div>
  )
}

function Scatter({ rows, field, label }: { rows: Row[]; field: RsiField; label: string }) {
  const box = useRef<HTMLDivElement>(null)
  const { w } = useSize(box)
  const h = 380
  const innerW = Math.max(0, w - PAD.left - PAD.right)
  const innerH = h - PAD.top - PAD.bottom
  const y = (rsi: number) => PAD.top + ((100 - rsi) / 100) * innerH
  const step = rows.length > 1 ? innerW / (rows.length - 1) : 0
  return (
    <div ref={box} className={styles.scatter}>
      {w > 0 && (
        <svg
          width={w}
          height={h}
          role="img"
          aria-label={`RSI 14 on ${label} for ${rows.length} coins, busiest on the left`}
        >
          {ZONES.map((z) => (
            <rect
              key={z.name}
              x={PAD.left}
              width={innerW}
              y={y(z.max)}
              height={y(z.min) - y(z.max)}
              className={styles.band}
              data-tone={z.tone}
            />
          ))}
          {[30, 50, 70].map((v) => (
            <g key={v}>
              <line
                x1={PAD.left}
                x2={PAD.left + innerW}
                y1={y(v)}
                y2={y(v)}
                className={styles.gridLine}
              />
              <text x={PAD.left - 6} y={y(v) + 4} textAnchor="end" className={styles.axis}>
                {v}
              </text>
            </g>
          ))}
          {rows.map((r, i) => {
            const rsi = r[field] ?? 50
            const cx = PAD.left + i * step
            const cy = y(rsi)
            const tone = zoneOf(rsi).tone
            const name = `${r.base}: RSI ${formatNumber(rsi)} on ${label}, ${formatPct(r.change_24h_pct)} in 24h`
            return (
              <a
                key={r.id}
                href={hrefFor({ chart: r.id })}
                aria-label={name}
                onClick={(e) => {
                  e.preventDefault()
                  navigate({ chart: r.id })
                }}
              >
                <title>{name}</title>
                <circle cx={cx} cy={cy} r={5} className={styles.dot} data-tone={tone} />
                <text
                  x={cx}
                  y={i % 2 === 0 ? cy - 8 : cy + 15}
                  textAnchor="middle"
                  className={styles.dotLabel}
                >
                  {r.base}
                </text>
              </a>
            )
          })}
        </svg>
      )}
    </div>
  )
}

type SortKey = RsiField | 'base' | 'change_24h_pct'

function RsiTable({ rows }: { rows: Row[] }) {
  const [sort, setSort] = useState<{ key: SortKey; dir: 1 | -1 }>({ key: 'rsi14_4h', dir: -1 })
  const sorted = useMemo(() => {
    const value = (r: Row) => (sort.key === 'base' ? r.base : r[sort.key])
    return [...rows].sort((a, b) => {
      const x = value(a)
      const y = value(b)
      if (x == null) return 1
      if (y == null) return -1
      return (x < y ? -1 : x > y ? 1 : 0) * sort.dir
    })
  }, [rows, sort])
  const header = (key: SortKey, text: string) => (
    <th
      scope="col"
      aria-sort={sort.key === key ? (sort.dir === 1 ? 'ascending' : 'descending') : undefined}
    >
      <button
        type="button"
        onClick={() =>
          setSort((s) => ({
            key,
            dir: s.key === key ? (-s.dir as 1 | -1) : key === 'base' ? 1 : -1,
          }))
        }
      >
        {text}
        <span aria-hidden="true">{sort.key === key ? (sort.dir === 1 ? ' ▲' : ' ▼') : ''}</span>
      </button>
    </th>
  )
  return (
    <div className={styles.tableWrap}>
      <table className={styles.rsiTable}>
        <caption className="visually-hidden">
          RSI 14 on four timeframes. Select a header to sort.
        </caption>
        <thead>
          <tr>
            {header('base', 'Coin')}
            {TIMEFRAMES.map((t) => header(t.field, `RSI ${t.label}`))}
            {header('change_24h_pct', 'Change 24h')}
          </tr>
        </thead>
        <tbody>
          {sorted.map((r) => (
            <tr key={r.id}>
              <th scope="row">
                <a
                  href={hrefFor({ chart: r.id })}
                  onClick={(e) => {
                    e.preventDefault()
                    navigate({ chart: r.id })
                  }}
                >
                  {r.base}
                </a>
              </th>
              {TIMEFRAMES.map((t) => {
                const v = r[t.field]
                return (
                  <td key={t.field} data-tone={v == null ? undefined : zoneOf(v).tone}>
                    {formatNumber(v)}
                  </td>
                )
              })}
              <td>{formatPct(r.change_24h_pct)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
