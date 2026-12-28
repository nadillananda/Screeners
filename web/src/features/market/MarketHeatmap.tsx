import { type CSSProperties, useMemo, useRef, useState } from 'react'
import ui from '../../components/ui.module.css'
import { formatPct, formatUsd, formatVolume } from '../../lib/format'
import type { Field } from '../../lib/protocol/Field'
import type { Row } from '../../lib/protocol/Row'
import type { Screen } from '../../lib/protocol/Screen'
import { navigate } from '../../lib/router'
import { useScreenerStore } from '../screener/store'
import styles from './Market.module.css'
import { squarify } from './treemap'
import { usePageScreen, useSize } from './usePageScreen'

type SizeBy = 'market_cap' | 'quote_volume_24h'
type ChangeField =
  'change_1h_pct' | 'change_4h_pct' | 'change_24h_pct' | 'change_7d_pct' | 'change_30d_pct'

const SIZES: { value: SizeBy; label: string }[] = [
  { value: 'market_cap', label: 'Market cap' },
  { value: 'quote_volume_24h', label: 'Volume 24h' },
]
/** `full` is the change that gets the strongest color on that timeframe. */
const CHANGES: { field: ChangeField; label: string; full: number }[] = [
  { field: 'change_1h_pct', label: '1h', full: 2 },
  { field: 'change_4h_pct', label: '4h', full: 4 },
  { field: 'change_24h_pct', label: '24h', full: 8 },
  { field: 'change_7d_pct', label: '7d', full: 15 },
  { field: 'change_30d_pct', label: '30d', full: 30 },
]
const COUNTS = [50, 100, 200]
const DEFAULT_CHANGE = CHANGES[2] as (typeof CHANGES)[number]

const COLUMNS: Field[] = [
  'market_cap',
  'change_1h_pct',
  'change_4h_pct',
  'change_7d_pct',
  'change_30d_pct',
]

/** One tile per coin: size by market cap or volume, color by price change. */
export function MarketHeatmap() {
  const [sizeBy, setSizeBy] = useState<SizeBy>('market_cap')
  const [change, setChange] = useState(DEFAULT_CHANGE)
  const [count, setCount] = useState(100)
  const screen = useMemo<Screen>(
    () => ({
      conditions:
        sizeBy === 'market_cap' ? [{ field: 'market_cap', rule: { op: 'gt', value: 0 } }] : [],
      quotes: [],
      ids: [],
      exchanges: [],
      sort: { field: sizeBy, dir: 'desc' },
      limit: count,
      hide_stables: true,
      group_by_coin: true,
      columns: COLUMNS,
    }),
    [sizeBy, count],
  )
  usePageScreen(screen)
  const rows = useScreenerStore((s) => s.rows)
  const box = useRef<HTMLUListElement>(null)
  const { w, h } = useSize(box)
  const byId = useMemo(() => new Map(rows.map((r) => [r.id, r])), [rows])
  const tiles = useMemo(
    () =>
      squarify(
        rows.map((r) => ({ id: r.id, value: r[sizeBy] ?? 0 })),
        w,
        h,
      ),
    [rows, sizeBy, w, h],
  )
  const sizeLabel = SIZES.find((s) => s.value === sizeBy)?.label ?? sizeBy

  return (
    <div className={styles.page}>
      <div className={styles.head}>
        <h1 className={styles.title}>Market heatmap</h1>
        <div className={styles.controls}>
          <Segmented
            label="Size by"
            options={SIZES.map((s) => [s.value, s.label])}
            value={sizeBy}
            onChange={(v) => setSizeBy(v as SizeBy)}
          />
          <Segmented
            label="Color by change over"
            options={CHANGES.map((c) => [c.field, c.label])}
            value={change.field}
            onChange={(v) => setChange(CHANGES.find((c) => c.field === v) ?? change)}
          />
          <Segmented
            label="Coins"
            options={COUNTS.map((n) => [String(n), String(n)])}
            value={String(count)}
            onChange={(v) => setCount(Number(v))}
          />
        </div>
      </div>
      <ul
        ref={box}
        className={styles.map}
        aria-label={`The top ${count} coins sized by ${sizeLabel.toLowerCase()} and colored by price change over ${change.label}`}
      >
        {tiles.length === 0 && <li className={styles.empty}>Loading coins…</li>}
        {tiles.map((t) => {
          const row = byId.get(t.id)
          if (!row) return null
          return <TileView key={t.id} row={row} tile={t} change={change} />
        })}
      </ul>
      <p className={styles.note}>
        Market cap from CoinGecko, prices and changes from the exchange. Stablecoins are left out.
        Pick a coin to open its chart.
      </p>
    </div>
  )
}

function TileView({
  row,
  tile,
  change,
}: {
  row: Row
  tile: { x: number; y: number; w: number; h: number }
  change: (typeof CHANGES)[number]
}) {
  const value = row[change.field]
  const strength = value == null ? 0 : Math.min(1, Math.abs(value) / change.full)
  const style = {
    left: tile.x,
    top: tile.y,
    width: tile.w,
    height: tile.h,
    // Up to 45%: stronger tints drop the text below 4.5:1 in the dark theme.
    '--mix': `${Math.round(12 + strength * 33)}%`,
    fontSize: `${Math.round(Math.max(10, Math.min(26, Math.min(tile.w / 5, tile.h / 3))))}px`,
  } as CSSProperties
  const showName = tile.w > 34 && tile.h > 22
  const showChange = tile.w > 46 && tile.h > 40
  const label = `${row.base}: ${formatPct(value)} over ${change.label}, market cap ${formatUsd(row.market_cap)}, volume ${formatVolume(row.quote_volume_24h)}`
  return (
    <li className={styles.tile} style={style}>
      <button
        type="button"
        className={styles.tileButton}
        data-dir={value == null || value === 0 ? 'flat' : value > 0 ? 'up' : 'down'}
        aria-label={label}
        title={label}
        onClick={() => navigate({ chart: row.id })}
      >
        {showName && <span className={styles.sym}>{row.base}</span>}
        {showChange && <span>{formatPct(value)}</span>}
      </button>
    </li>
  )
}

/** A labelled row of toggle buttons. */
export function Segmented({
  label,
  options,
  value,
  onChange,
}: {
  label: string
  options: [string, string][]
  value: string
  onChange: (value: string) => void
}) {
  return (
    <div className={styles.control}>
      <span className={styles.controlLabel}>{label}</span>
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset breaks inline flex layout in Chrome; role="group" is valid ARIA */}
      <div role="group" className={ui.segmented} aria-label={label}>
        {options.map(([v, text]) => (
          <button key={v} type="button" aria-pressed={v === value} onClick={() => onChange(v)}>
            {text}
          </button>
        ))}
      </div>
    </div>
  )
}
