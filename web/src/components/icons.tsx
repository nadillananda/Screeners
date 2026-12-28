/**
 * Line icons drawn for Screeners on a 20x20 grid. They inherit the text
 * color and are hidden from screen readers; the button around each icon
 * carries the accessible name.
 */
import type { ReactNode, SVGProps } from 'react'

function Icon({ children, ...rest }: SVGProps<SVGSVGElement> & { children: ReactNode }) {
  return (
    <svg
      width="20"
      height="20"
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {children}
    </svg>
  )
}

const dot = (cx: number, cy: number) => (
  <circle cx={cx} cy={cy} r="1.7" fill="currentColor" stroke="none" />
)

export const icons = {
  cursor: (
    <Icon>
      <path d="M5 3.5l9 6.2-4 .9 2.3 4.6-1.8.9-2.3-4.6L5 14.2z" />
    </Icon>
  ),
  trend: (
    <Icon>
      <path d="M4.5 15.5l11-11" />
      {dot(4.5, 15.5)}
      {dot(15.5, 4.5)}
    </Icon>
  ),
  ray: (
    <Icon>
      <path d="M4.5 15.5L17 3" />
      <path d="M13 3h4v4" />
      {dot(4.5, 15.5)}
    </Icon>
  ),
  extended: (
    <Icon>
      <path d="M2.5 17.5l15-15" />
      {dot(7, 13)}
      {dot(13, 7)}
    </Icon>
  ),
  hline: (
    <Icon>
      <path d="M2.5 10h15" />
      {dot(10, 10)}
    </Icon>
  ),
  hray: (
    <Icon>
      <path d="M5 10h12.5" />
      <path d="M14.5 7l3 3-3 3" />
      {dot(5, 10)}
    </Icon>
  ),
  vline: (
    <Icon>
      <path d="M10 2.5v15" />
      {dot(10, 10)}
    </Icon>
  ),
  channel: (
    <Icon>
      <path d="M3 12.5l10-8" />
      <path d="M7 16l10-8" />
      <path d="M5 14.2l10-8" strokeDasharray="1.5 2" strokeWidth="1.2" />
    </Icon>
  ),
  rect: (
    <Icon>
      <rect x="3.5" y="5" width="13" height="10" rx="1" />
    </Icon>
  ),
  fib: (
    <Icon>
      <path d="M3 4h14M3 8h10M3 12h12M3 16h14" />
    </Icon>
  ),
  measure: (
    <Icon>
      <path d="M10 3v14" />
      <path d="M7 6l3-3 3 3M7 14l3 3 3-3" />
      <path d="M3.5 3h3M3.5 17h3" />
    </Icon>
  ),
  long: (
    <Icon>
      <rect x="3" y="3.5" width="14" height="13" rx="1.2" />
      <path d="M3 11h14" />
      <path d="M10 9V5.5M8.2 7.3L10 5.5l1.8 1.8" />
    </Icon>
  ),
  short: (
    <Icon>
      <rect x="3" y="3.5" width="14" height="13" rx="1.2" />
      <path d="M3 9h14" />
      <path d="M10 11v3.5M8.2 12.7l1.8 1.8 1.8-1.8" />
    </Icon>
  ),
  text: (
    <Icon>
      <path d="M4.5 5h11M10 5v11M7.5 16h5" />
    </Icon>
  ),
  arrow: (
    <Icon>
      <path d="M4.5 15.5l11-11" />
      <path d="M9.5 4.5h6v6" />
    </Icon>
  ),
  cross: (
    <Icon>
      <path d="M2.5 10h15M10 2.5v15" />
      {dot(10, 10)}
    </Icon>
  ),
  regression: (
    <Icon>
      <path d="M3 14.5l14-7" strokeDasharray="2 2" />
      <path d="M3 11l14-7M3 18l14-7" />
    </Icon>
  ),
  pitchfork: (
    <Icon>
      <path d="M3 10h6" />
      <path d="M9 5v10" />
      <path d="M9 5h8M9 10h8M9 15h8" />
      {dot(3, 10)}
    </Icon>
  ),
  ellipse: (
    <Icon>
      <ellipse cx="10" cy="10" rx="7" ry="5" />
    </Icon>
  ),
  triangle: (
    <Icon>
      <path d="M10 4l7 12H3z" />
    </Icon>
  ),
  fibext: (
    <Icon>
      <path d="M3 16l4-6 3 3" strokeDasharray="1.5 2" strokeWidth="1.2" />
      <path d="M10 4h7M10 8h7M10 12h7" />
    </Icon>
  ),
  avwap: (
    <Icon>
      <path d="M3 15c3-1 4-6 7-6s4 3 7 1" />
      <path d="M3 17.5V12" />
      {dot(3, 15)}
    </Icon>
  ),
  pricelabel: (
    <Icon>
      <path d="M4 16l4-4" />
      <rect x="8" y="5" width="9" height="6" rx="1.2" />
      {dot(4, 16)}
    </Icon>
  ),
  list: (
    <Icon>
      <path d="M7 5h10M7 10h10M7 15h10" />
      {dot(3.5, 5)}
      {dot(3.5, 10)}
      {dot(3.5, 15)}
    </Icon>
  ),
  replay: (
    <Icon>
      <path d="M4 10a6 6 0 116 6" />
      <path d="M4 5v5h5" />
    </Icon>
  ),
  play: (
    <Icon>
      <path d="M7 5l8 5-8 5z" fill="currentColor" />
    </Icon>
  ),
  pause: (
    <Icon>
      <path d="M7 5v10M13 5v10" strokeWidth="2.2" />
    </Icon>
  ),
  stepForward: (
    <Icon>
      <path d="M5 5l7 5-7 5z" fill="currentColor" />
      <path d="M15 5v10" strokeWidth="2" />
    </Icon>
  ),
  stepBack: (
    <Icon>
      <path d="M15 5l-7 5 7 5z" fill="currentColor" />
      <path d="M5 5v10" strokeWidth="2" />
    </Icon>
  ),
  layout: (
    <Icon>
      <rect x="3" y="3.5" width="14" height="13" rx="1.2" />
      <path d="M10 3.5v13M3 10h14" />
    </Icon>
  ),
  keyboard: (
    <Icon>
      <rect x="2.5" y="5" width="15" height="10" rx="1.5" />
      <path d="M5.5 8h1M9.5 8h1M13.5 8h1M5.5 12h9" />
    </Icon>
  ),
  flip: (
    <Icon>
      <path d="M10 2.5v15" strokeDasharray="1.5 2" strokeWidth="1.2" />
      <path d="M7 6l-4 4 4 4M13 6l4 4-4 4" />
    </Icon>
  ),
  magnet: (
    <Icon>
      <path d="M5 4v6a5 5 0 0010 0V4" />
      <path d="M5 7h3M12 7h3" />
    </Icon>
  ),
  lock: (
    <Icon>
      <rect x="4.5" y="9" width="11" height="8" rx="1.5" />
      <path d="M7 9V6.5a3 3 0 016 0V9" />
    </Icon>
  ),
  unlock: (
    <Icon>
      <rect x="4.5" y="9" width="11" height="8" rx="1.5" />
      <path d="M7 9V6.5a3 3 0 015.8-1" />
    </Icon>
  ),
  eye: (
    <Icon>
      <path d="M2 10s3-5.5 8-5.5S18 10 18 10s-3 5.5-8 5.5S2 10 2 10z" />
      <circle cx="10" cy="10" r="2.3" />
    </Icon>
  ),
  eyeOff: (
    <Icon>
      <path d="M3 3l14 14" />
      <path d="M8.3 4.8A8.6 8.6 0 0110 4.5c5 0 8 5.5 8 5.5a14 14 0 01-2.4 3M12 15.2a8 8 0 01-2 .3c-5 0-8-5.5-8-5.5a14 14 0 013-3.6" />
    </Icon>
  ),
  trash: (
    <Icon>
      <path d="M3.5 5.5h13M8 5.5V4h4v1.5M5.5 5.5l.8 11h7.4l.8-11" />
    </Icon>
  ),
  undo: (
    <Icon>
      <path d="M7.5 5L4 8.5 7.5 12" />
      <path d="M4 8.5h8a4 4 0 010 8H9" />
    </Icon>
  ),
  redo: (
    <Icon>
      <path d="M12.5 5L16 8.5 12.5 12" />
      <path d="M16 8.5H8a4 4 0 000 8h3" />
    </Icon>
  ),
  camera: (
    <Icon>
      <path d="M3 7.5a1.5 1.5 0 011.5-1.5h2l1.2-2h4.6l1.2 2h2A1.5 1.5 0 0117 7.5v7a1.5 1.5 0 01-1.5 1.5h-11A1.5 1.5 0 013 14.5z" />
      <circle cx="10" cy="11" r="3" />
    </Icon>
  ),
  expand: (
    <Icon>
      <path d="M3.5 8V3.5H8M12 3.5h4.5V8M16.5 12v4.5H12M8 16.5H3.5V12" />
    </Icon>
  ),
  shrink: (
    <Icon>
      <path d="M8 3.5V8H3.5M16.5 8H12V3.5M12 16.5V12h4.5M3.5 12H8v4.5" />
    </Icon>
  ),
  indicators: (
    <Icon>
      <path d="M2.5 14c2.5 0 3-8 5.5-8s3 6 5 6 2.5-3 4.5-3" />
      <path d="M2.5 17.5h15" strokeWidth="1.2" />
    </Icon>
  ),
  candles: (
    <Icon>
      <path d="M6 3v3M6 13v4M14 3v2M14 12v5" />
      <rect x="4" y="6" width="4" height="7" rx="0.6" />
      <rect x="12" y="5" width="4" height="7" rx="0.6" fill="currentColor" />
    </Icon>
  ),
  back: (
    <Icon>
      <path d="M12.5 4.5L7 10l5.5 5.5" />
    </Icon>
  ),
  star: (
    <Icon>
      <path d="M10 3l2.1 4.4 4.8.6-3.5 3.3.9 4.7L10 13.8 5.7 16l.9-4.7L3.1 8l4.8-.6z" />
    </Icon>
  ),
  starFilled: (
    <Icon fill="currentColor">
      <path d="M10 3l2.1 4.4 4.8.6-3.5 3.3.9 4.7L10 13.8 5.7 16l.9-4.7L3.1 8l4.8-.6z" />
    </Icon>
  ),
  search: (
    <Icon>
      <circle cx="8.5" cy="8.5" r="5" />
      <path d="M12.3 12.3L17 17" />
    </Icon>
  ),
  filter: (
    <Icon>
      <path d="M3 5h14M5.5 10h9M8 15h4" />
    </Icon>
  ),
  columns: (
    <Icon>
      <rect x="3" y="4" width="14" height="12" rx="1.2" />
      <path d="M7.7 4v12M12.3 4v12" />
    </Icon>
  ),
  bell: (
    <Icon>
      <path d="M10 3.5a4.5 4.5 0 00-4.5 4.5v2.7L4 13.6h12l-1.5-2.9V8A4.5 4.5 0 0010 3.5z" />
      <path d="M8.2 16a1.9 1.9 0 003.6 0" />
    </Icon>
  ),
  user: (
    <Icon>
      <circle cx="10" cy="7" r="3.2" />
      <path d="M3.8 16.5c.9-3 3.3-4.6 6.2-4.6s5.3 1.6 6.2 4.6" />
    </Icon>
  ),
  key: (
    <Icon>
      <circle cx="6.8" cy="10" r="3.3" />
      <path d="M10.1 10H17M14.4 10v2.7M16.8 10v2" />
    </Icon>
  ),
  copy: (
    <Icon>
      <rect x="7" y="7" width="9" height="9" rx="1.5" />
      <path d="M13 7V5.5A1.5 1.5 0 0011.5 4h-6A1.5 1.5 0 004 5.5v6A1.5 1.5 0 005.5 13H7" />
    </Icon>
  ),
  signOut: (
    <Icon>
      <path d="M8 4H5.5A1.5 1.5 0 004 5.5v9A1.5 1.5 0 005.5 16H8" />
      <path d="M11.5 6.5L15 10l-3.5 3.5M15 10H8" />
    </Icon>
  ),
  link: (
    <Icon>
      <path d="M8.5 11.5a3 3 0 004.2 0l2.6-2.6a3 3 0 00-4.2-4.2l-.9.9" />
      <path d="M11.5 8.5a3 3 0 00-4.2 0l-2.6 2.6a3 3 0 004.2 4.2l.9-.9" />
    </Icon>
  ),
  sun: (
    <Icon>
      <circle cx="10" cy="10" r="3.2" />
      <path d="M10 2.5v1.8M10 15.7v1.8M2.5 10h1.8M15.7 10h1.8M4.7 4.7l1.3 1.3M14 14l1.3 1.3M4.7 15.3L6 14M14 6l1.3-1.3" />
    </Icon>
  ),
  moon: (
    <Icon>
      <path d="M16 12.5A6.5 6.5 0 017.5 4a6.5 6.5 0 108.5 8.5z" />
    </Icon>
  ),
  monitor: (
    <Icon>
      <rect x="3" y="4" width="14" height="9.5" rx="1.2" />
      <path d="M7.5 16.5h5M10 13.5v3" />
    </Icon>
  ),
  close: (
    <Icon>
      <path d="M5 5l10 10M15 5L5 15" />
    </Icon>
  ),
  settings: (
    <Icon>
      <circle cx="10" cy="10" r="2.5" />
      <path d="M10 2.8v2M10 15.2v2M2.8 10h2M15.2 10h2M4.9 4.9l1.4 1.4M13.7 13.7l1.4 1.4M4.9 15.1l1.4-1.4M13.7 6.3l1.4-1.4" />
    </Icon>
  ),
  plus: (
    <Icon>
      <path d="M10 4v12M4 10h12" />
    </Icon>
  ),
  chevronDown: (
    <Icon>
      <path d="M5.5 8l4.5 4.5L14.5 8" />
    </Icon>
  ),
  panel: (
    <Icon>
      <rect x="3" y="4" width="14" height="12" rx="1.2" />
      <path d="M12.5 4v12" />
    </Icon>
  ),
  download: (
    <Icon>
      <path d="M10 3.5v9M6.2 9l3.8 3.8L13.8 9" />
      <path d="M4 14.5v2h12v-2" />
    </Icon>
  ),
  more: (
    <Icon>
      {dot(4.5, 10)}
      {dot(10, 10)}
      {dot(15.5, 10)}
    </Icon>
  ),
  reset: (
    <Icon>
      <path d="M4 10a6 6 0 106-6H8" />
      <path d="M9.5 1.8L7.3 4l2.2 2.2" />
    </Icon>
  ),
} as const

export type IconName = keyof typeof icons
