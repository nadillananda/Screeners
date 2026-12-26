/**
 * Volume profile of the bars on screen, drawn as rows from the right edge
 * of the price pane, behind the candles. The busiest row (point of control)
 * gets a line across the pane; rows inside the value area are stronger.
 */
import type {
  IChartApi,
  IPrimitivePaneRenderer,
  IPrimitivePaneView,
  ISeriesApi,
  ISeriesPrimitive,
  SeriesAttachedParameter,
  SeriesType,
  Time,
} from 'lightweight-charts'
import { volumeProfile } from '../indicators/extra'
import type { Bar } from '../types'

type DrawTarget = Parameters<IPrimitivePaneRenderer['draw']>[0]

/** Widest row, as a share of the pane width. */
const MAX_WIDTH = 0.28

export class VolumeProfileOverlay implements ISeriesPrimitive<Time> {
  rows = 24
  valueShare = 0.7
  color = '#4c9dff'
  up = '#35c98a'
  down = '#f2646f'
  visible = true
  private chart: IChartApi | null = null
  private series: ISeriesApi<SeriesType> | null = null
  private request: (() => void) | null = null
  private readonly view: IPrimitivePaneView

  /** `bars` returns what the chart currently shows. */
  constructor(private readonly bars: () => readonly Bar[]) {
    const renderer: IPrimitivePaneRenderer = { draw: (target) => this.paint(target) }
    this.view = { zOrder: () => 'bottom', renderer: () => renderer }
  }

  attached({ chart, series, requestUpdate }: SeriesAttachedParameter<Time>): void {
    this.chart = chart as IChartApi
    this.series = series
    this.request = requestUpdate
  }

  detached(): void {
    this.chart = null
    this.series = null
    this.request = null
  }

  refresh(): void {
    this.request?.()
  }

  paneViews(): readonly IPrimitivePaneView[] {
    return this.visible ? [this.view] : []
  }

  updateAllViews(): void {}

  private paint(target: DrawTarget): void {
    const chart = this.chart
    const series = this.series
    if (!chart || !series) return
    const range = chart.timeScale().getVisibleLogicalRange()
    const all = this.bars()
    if (!range || all.length === 0) return
    const from = Math.max(0, Math.floor(range.from))
    const to = Math.min(all.length - 1, Math.ceil(range.to))
    if (to - from < 2) return
    const profile = volumeProfile(all.slice(from, to + 1), this.rows, this.valueShare)
    if (!profile) return
    const peak = Math.max(...profile.rows.map((r) => r.up + r.down))
    if (peak <= 0) return
    // biome-ignore lint/correctness/useHookAtTopLevel: fancy-canvas method, not a React hook
    target.useMediaCoordinateSpace(({ context: c, mediaSize }) => {
      const maxWidth = mediaSize.width * MAX_WIDTH
      const right = mediaSize.width
      const [vaFrom, vaTo] = profile.valueArea
      profile.rows.forEach((row, i) => {
        const yTop = series.priceToCoordinate(row.high)
        const yBottom = series.priceToCoordinate(row.low)
        if (yTop == null || yBottom == null) return
        const y = Math.min(yTop, yBottom)
        const h = Math.max(1, Math.abs(yBottom - yTop) - 1)
        const inside = i >= vaFrom && i <= vaTo
        const upW = (row.up / peak) * maxWidth
        const downW = (row.down / peak) * maxWidth
        c.globalAlpha = inside ? 0.42 : 0.2
        c.fillStyle = this.up
        c.fillRect(right - upW, y, upW, h)
        c.fillStyle = this.down
        c.fillRect(right - upW - downW, y, downW, h)
      })
      const poc = profile.rows[profile.poc]
      const pocY = poc ? series.priceToCoordinate((poc.high + poc.low) / 2) : null
      if (pocY != null) {
        c.globalAlpha = 0.9
        c.strokeStyle = this.color
        c.lineWidth = 1
        c.setLineDash([6, 4])
        c.beginPath()
        c.moveTo(0, pocY)
        c.lineTo(right, pocY)
        c.stroke()
        c.setLineDash([])
      }
      c.globalAlpha = 1
    })
  }
}
