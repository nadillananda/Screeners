import { cssVar } from '../../lib/theme'
import type { ChartTheme } from './chartController'

/** Chart colors come from the same CSS tokens as the rest of the app. */
export function readChartTheme(): ChartTheme {
  return {
    bg: cssVar('--bg', '#0b1016'),
    grid: cssVar('--chart-grid', '#141d27'),
    border: cssVar('--border', '#223041'),
    muted: cssVar('--text-muted', '#8b9bb0'),
    text: cssVar('--text', '#e6edf3'),
    up: cssVar('--up', '#35c98a'),
    down: cssVar('--down', '#f2646f'),
    labelBg: cssVar('--bg-raised', '#121a23'),
    handleFill: cssVar('--bg', '#0b1016'),
  }
}
