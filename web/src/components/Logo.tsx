import { useId } from 'react'
import { LOGO_WIDTH, WORDMARK_D, WORDMARK_TRANSFORM } from './logoPaths'

/**
 * The Screeners logo: a lens over three rising candles, the tallest breaking
 * out through the rim, next to the wordmark. Ink follows `currentColor`.
 * Geometry matches scripts/brand/build_logo.py.
 */
export function Logo({
  height = 28,
  withWordmark = true,
}: {
  height?: number
  withWordmark?: boolean
}) {
  const gid = useId().replace(/:/g, '')
  const width = withWordmark ? LOGO_WIDTH : 48
  const fill = `url(#${gid})`
  const candles: [number, number, number, number, number, number][] = [
    [14.5, 19, 29, 21, 27, 0.5],
    [21.5, 12.5, 26, 15, 23, 0.75],
    [28.5, 1.5, 21.5, 6.5, 19, 1],
  ]
  return (
    <svg
      viewBox={`0 0 ${width} 48`}
      height={height}
      width={(height * width) / 48}
      role="img"
      aria-label="Screeners"
    >
      <defs>
        <linearGradient id={gid} x1="0" y1="0" x2="0" y2="48" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#45e0a0" />
          <stop offset="1" stopColor="#1fa971" />
        </linearGradient>
      </defs>
      <path
        d="M35.095 15.870A15 15 0 1 1 24.882 6.511"
        fill="none"
        stroke="currentColor"
        strokeWidth="4.5"
      />
      <path d="M32.6 32.6L42.5 42.5" stroke="currentColor" strokeWidth="6" strokeLinecap="round" />
      {candles.map(([x, wt, wb, bt, bb, op]) => (
        <g key={x} opacity={op}>
          <path d={`M${x} ${wt}V${wb}`} stroke={fill} strokeWidth="1.8" strokeLinecap="round" />
          <rect x={x - 2.2} y={bt} width="4.4" height={bb - bt} rx="1" fill={fill} />
        </g>
      ))}
      {withWordmark && <path transform={WORDMARK_TRANSFORM} d={WORDMARK_D} fill="currentColor" />}
    </svg>
  )
}
