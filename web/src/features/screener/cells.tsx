import { type CSSProperties, type ReactNode, useEffect, useRef, useState } from 'react'
import { icons } from '../../components/icons'
import { exchangeName } from '../../lib/exchanges'
import { direction, formatPct } from '../../lib/format'
import type { Row } from '../../lib/protocol/Row'
import styles from './ScreenerTable.module.css'
import { useScreenerStore } from './store'

const FLASH_MS = 600
/** A move this big (in percent) gets the strongest tint. */
const HEAT_FULL_AT = 12

/** Briefly tints its content when `value` goes up or down. */
export function Flash({ value, children }: { value: number; children: ReactNode }) {
  const previous = useRef(value)
  const [flash, setFlash] = useState<'up' | 'down' | null>(null)

  useEffect(() => {
    if (value === previous.current) return
    setFlash(value > previous.current ? 'up' : 'down')
    previous.current = value
    const timer = setTimeout(() => setFlash(null), FLASH_MS)
    return () => clearTimeout(timer)
  }, [value])

  const className =
    flash === 'up' ? styles.flashUp : flash === 'down' ? styles.flashDown : undefined
  return <span className={className}>{children}</span>
}

/** Percentage colored by sign, with a background tint that grows with size. */
export function Pct({ value, heat = false }: { value: number | null; heat?: boolean }) {
  const d = direction(value)
  const tone = d > 0 ? styles.up : d < 0 ? styles.down : ''
  if (!heat || value == null || d === 0) return <span className={tone}>{formatPct(value)}</span>
  const strength = Math.min(Math.abs(value) / HEAT_FULL_AT, 1)
  const style = { '--heat': `${Math.round(6 + strength * 30)}%` } as CSSProperties
  return (
    <span className={d > 0 ? styles.heatUp : styles.heatDown} style={style}>
      {formatPct(value)}
    </span>
  )
}

export function PairName({ row }: { row: Row }) {
  // Only worth the space when more than one exchange is live.
  const many = useScreenerStore((s) => (s.summary?.exchanges.length ?? 0) > 1)
  return (
    <span className={styles.symbol}>
      <span className={styles.base}>{row.base}</span>
      <span className={styles.quote}>/{row.quote}</span>
      {many && <span className={styles.exchange}>{exchangeName(row.exchange)}</span>}
      {row.markets != null && row.markets > 1 && (
        <span className={styles.exchange} title={`${row.markets} pairs of ${row.base}, merged`}>
          {row.markets} markets
        </span>
      )}
    </span>
  )
}

export function WatchStar({ id, base }: { id: string; base: string }) {
  const watched = useScreenerStore((s) => s.watchlist.includes(id))
  const toggle = useScreenerStore((s) => s.toggleWatch)
  return (
    <button
      type="button"
      className={styles.star}
      data-on={watched}
      aria-label={watched ? `Remove ${base} from watchlist` : `Add ${base} to watchlist`}
      aria-pressed={watched}
      onClick={(e) => {
        e.stopPropagation()
        toggle(id)
      }}
      onKeyDown={(e) => e.stopPropagation()}
    >
      {watched ? icons.starFilled : icons.star}
    </button>
  )
}
