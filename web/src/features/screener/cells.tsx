import { type ReactNode, useEffect, useRef, useState } from 'react'
import { direction, formatPct } from '../../lib/format'
import type { Row } from '../../lib/protocol/Row'
import styles from './ScreenerTable.module.css'

const FLASH_MS = 600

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

/** Percentage colored by sign. The sign character carries the meaning too. */
export function Pct({ value }: { value: number | null }) {
  const d = direction(value)
  const className = d > 0 ? styles.up : d < 0 ? styles.down : undefined
  return <span className={className}>{formatPct(value)}</span>
}

export function PairName({ row }: { row: Row }) {
  return (
    <span className={styles.symbol}>
      <span className={styles.base}>{row.base}</span>
      <span className={styles.quote}>/{row.quote}</span>
    </span>
  )
}
