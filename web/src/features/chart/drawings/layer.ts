/**
 * Paints every drawing on top of the price pane. Implemented as a series
 * primitive, so it pans, zooms and rescales together with the chart.
 */
import type {
  IChartApi,
  IPrimitivePaneRenderer,
  IPrimitivePaneView,
  ISeriesApi,
  ISeriesPrimitive,
  ISeriesPrimitiveAxisView,
  Logical,
  SeriesAttachedParameter,
  SeriesType,
  Time,
} from 'lightweight-charts'
import type { Bar } from '../types'
import type { Drawing } from './model'
import { buildShape, hitShape, type Pt, type Shape, type ShapeContext } from './shapes'
import { TimeAxis } from './timeAxis'

type DrawTarget = Parameters<IPrimitivePaneRenderer['draw']>[0]

export interface LayerTheme {
  text: string
  up: string
  down: string
  labelBg: string
  handleFill: string
}

const OFFSCREEN = -100_000
const FONT = '12px system-ui, -apple-system, "Segoe UI", sans-serif'

class PriceLabel implements ISeriesPrimitiveAxisView {
  constructor(
    private readonly y: number,
    private readonly label: string,
    private readonly color: string,
  ) {}
  coordinate() {
    return this.y
  }
  text() {
    return this.label
  }
  textColor() {
    return '#ffffff'
  }
  backColor() {
    return this.color
  }
  visible() {
    return true
  }
  tickVisible() {
    return true
  }
}

export class DrawingLayer implements ISeriesPrimitive<Time> {
  axis = new TimeAxis([], 60)
  formatPrice: (price: number) => string = (p) => p.toFixed(2)
  formatSpan: (seconds: number) => string = (s) => `${s}s`
  selectedId: string | null = null
  hoverId: string | null = null
  /** The bars on the chart, for tools computed from data (VWAP, regression). */
  bars: () => readonly Bar[] = () => []

  private chart: IChartApi | null = null
  private series: ISeriesApi<SeriesType> | null = null
  private request: (() => void) | null = null
  private drawings: Drawing[] = []
  /** Replaces a stored drawing while it is being dragged. */
  private preview: Drawing | null = null
  private draft: Drawing | null = null
  private hidden = false
  private shapes: { drawing: Drawing; shape: Shape }[] = []
  private axisViews: ISeriesPrimitiveAxisView[] = []
  private readonly view: IPrimitivePaneView

  constructor(private theme: LayerTheme) {
    const renderer: IPrimitivePaneRenderer = { draw: (target) => this.paint(target) }
    this.view = { zOrder: () => 'top', renderer: () => renderer }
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

  paneViews(): readonly IPrimitivePaneView[] {
    return [this.view]
  }

  priceAxisViews(): readonly ISeriesPrimitiveAxisView[] {
    return this.axisViews
  }

  updateAllViews(): void {
    this.rebuild()
  }

  setTheme(theme: LayerTheme): void {
    this.theme = theme
    this.refresh()
  }

  setDrawings(drawings: Drawing[]): void {
    this.drawings = drawings
    this.refresh()
  }

  setPreview(drawing: Drawing | null): void {
    this.preview = drawing
    this.refresh()
  }

  setDraft(drawing: Drawing | null): void {
    this.draft = drawing
    this.refresh()
  }

  setHidden(hidden: boolean): void {
    this.hidden = hidden
    this.refresh()
  }

  refresh(): void {
    this.request?.()
  }

  /** The drawing as currently shown (preview while dragging). */
  current(id: string): Drawing | undefined {
    if (this.preview?.id === id) return this.preview
    return this.drawings.find((d) => d.id === id)
  }

  /** Topmost drawing under the point, if any. */
  pick(pt: Pt): { id: string; handle: number | null } | null {
    if (this.hidden) return null
    for (let i = this.shapes.length - 1; i >= 0; i--) {
      const entry = this.shapes[i]
      if (!entry) continue
      const hit = hitShape(entry.shape, pt)
      if (hit) {
        // Handles only count on the selected drawing.
        const handle = entry.drawing.id === this.selectedId ? hit.handle : null
        return { id: entry.drawing.id, handle }
      }
    }
    return null
  }

  private context(): ShapeContext | null {
    const chart = this.chart
    const series = this.series
    if (!chart || !series) return null
    const ts = chart.timeScale()
    const size = chart.paneSize(0)
    return {
      toPt: (a) => ({
        x: ts.logicalToCoordinate(this.axis.toLogical(a.time) as Logical) ?? OFFSCREEN,
        y: series.priceToCoordinate(a.price) ?? OFFSCREEN,
      }),
      width: size.width,
      height: size.height,
      formatPrice: this.formatPrice,
      barsBetween: (a, b) => this.axis.barsBetween(a, b),
      formatSpan: this.formatSpan,
      colors: this.theme,
      bars: this.bars(),
      logical: (time) => this.axis.toLogical(time),
      timeAt: (logical) => this.axis.toTime(logical),
    }
  }

  private rebuild(): void {
    const ctx = this.context()
    this.shapes = []
    this.axisViews = []
    if (!ctx || this.hidden || this.axis.length === 0) return
    const list = this.drawings
      .filter((d) => !d.hidden)
      .map((d) => (this.preview?.id === d.id ? this.preview : d))
    if (this.draft) list.push(this.draft)
    for (const drawing of list) {
      this.shapes.push({ drawing, shape: buildShape(drawing, ctx) })
    }
    // Price axis tags: always for horizontal levels, all anchors for the selection.
    for (const d of list) {
      const selected = d.id === this.selectedId || d === this.draft
      const levels = d.kind === 'hline' || d.kind === 'hray' || d.kind === 'cross'
      if (!selected && !levels) continue
      // Tools placed by time only have no meaningful anchor price.
      if (['text', 'vline', 'avwap', 'regression'].includes(d.kind)) continue
      for (const a of d.anchors) {
        const y = this.series?.priceToCoordinate(a.price)
        if (y != null) this.axisViews.push(new PriceLabel(y, this.formatPrice(a.price), d.color))
      }
    }
  }

  private paint(target: DrawTarget): void {
    // biome-ignore lint/correctness/useHookAtTopLevel: fancy-canvas method, not a React hook
    target.useMediaCoordinateSpace(({ context: c }) => {
      c.save()
      c.font = FONT
      c.lineCap = 'round'
      for (const { drawing, shape } of this.shapes) {
        const emphasis = drawing.id === this.hoverId || drawing.id === this.selectedId ? 1 : 0
        this.paintShape(c, shape, emphasis)
        if (drawing.id === this.selectedId || drawing === this.draft) {
          this.paintHandles(c, shape.handles, drawing.color)
        }
      }
      c.restore()
    })
  }

  private paintShape(c: CanvasRenderingContext2D, s: Shape, emphasis: number): void {
    for (const b of s.boxes) {
      if (b.fill) {
        c.globalAlpha = b.alpha ?? 1
        c.fillStyle = b.fill
        if (b.poly && b.poly.length > 2) {
          c.beginPath()
          b.poly.forEach((p, i) => {
            if (i === 0) c.moveTo(p.x, p.y)
            else c.lineTo(p.x, p.y)
          })
          c.closePath()
          c.fill()
        } else {
          c.fillRect(b.x, b.y, b.w, b.h)
        }
      }
      if (b.stroke) {
        c.globalAlpha = 1
        c.strokeStyle = b.stroke
        c.lineWidth = 1 + emphasis
        c.setLineDash([])
        c.strokeRect(b.x, b.y, b.w, b.h)
      }
    }
    for (const l of s.lines) {
      c.globalAlpha = l.alpha ?? 1
      c.strokeStyle = l.color
      c.lineWidth = l.width + emphasis
      c.setLineDash(l.dash ?? [])
      c.beginPath()
      c.moveTo(l.a.x, l.a.y)
      c.lineTo(l.b.x, l.b.y)
      c.stroke()
    }
    c.globalAlpha = 1
    c.setLineDash([])
    for (const t of s.labels) {
      c.textAlign = t.align
      c.textBaseline = t.baseline
      if (t.bg) {
        const w = c.measureText(t.text).width + 12
        const h = 20
        const x = t.align === 'center' ? t.x - w / 2 : t.align === 'right' ? t.x - w : t.x
        const y = t.baseline === 'middle' ? t.y - h / 2 : t.baseline === 'bottom' ? t.y - h : t.y
        c.fillStyle = t.bg
        roundRect(c, x, y, w, h, 4)
        c.fill()
        c.fillStyle = t.color
        const tx = t.align === 'center' ? t.x : t.align === 'right' ? t.x - 6 : t.x + 6
        c.textBaseline = 'middle'
        c.fillText(t.text, tx, y + h / 2)
      } else {
        c.fillStyle = t.color
        c.fillText(t.text, t.x, t.y)
      }
    }
  }

  private paintHandles(c: CanvasRenderingContext2D, handles: Pt[], color: string): void {
    for (const h of handles) {
      c.beginPath()
      c.arc(h.x, h.y, 5, 0, Math.PI * 2)
      c.fillStyle = this.theme.handleFill
      c.fill()
      c.lineWidth = 2
      c.strokeStyle = color
      c.stroke()
    }
  }
}

function roundRect(
  c: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  c.beginPath()
  c.moveTo(x + r, y)
  c.arcTo(x + w, y, x + w, y + h, r)
  c.arcTo(x + w, y + h, x, y + h, r)
  c.arcTo(x, y + h, x, y, r)
  c.arcTo(x, y, x + w, y, r)
  c.closePath()
}
