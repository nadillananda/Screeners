/**
 * Pointer handling for drawings: placing new ones, selecting, dragging
 * handles or whole drawings, and snapping to candles with the magnet.
 *
 * Listeners run in the capture phase on the chart container. When a pointer
 * press belongs to a drawing, the matching mouse and touch events are stopped
 * there, so the chart does not pan underneath.
 */
import type { IChartApi, ISeriesApi, Logical, SeriesType } from 'lightweight-charts'
import type { Bar } from '../types'
import type { DrawingLayer } from './layer'
import { type Anchor, type Drawing, newId, type Tool, type ToolKind, toolInfo } from './model'
import type { Pt } from './shapes'

export interface InteractionHooks {
  tool(): Tool
  magnet(): boolean
  /** All drawings locked: select only, no moving. */
  locked(): boolean
  style(): { color: string; width: number }
  bars(): readonly Bar[]
  onCreate(d: Drawing): void
  onCommit(d: Drawing): void
  onSelect(id: string | null): void
  onToolDone(): void
  onEditText(d: Drawing, at: Pt): void
}

/** Pixels the pointer must travel before a press counts as a drag. */
const DRAG_SLOP = 5
/** Magnet reach in pixels. */
const MAGNET_PX = 28
/** Position tools: default width in bars and stop distance. */
const POSITION_BARS = 24
const POSITION_RISK = 0.015

type State =
  | { mode: 'idle' }
  | { mode: 'placing'; kind: ToolKind; anchors: Anchor[]; downAt: Pt | null }
  | {
      mode: 'dragging'
      original: Drawing
      handle: number | null
      start: { logical: number; price: number }
      downAt: Pt
      moved: boolean
    }

export class DrawingInteraction {
  private state: State = { mode: 'idle' }
  /** True while a press belongs to us; mirrors are stopped too. */
  private claimed = false
  private readonly listeners: [string, EventListener][] = []

  constructor(
    private readonly el: HTMLElement,
    private readonly chart: IChartApi,
    private series: ISeriesApi<SeriesType>,
    private readonly layer: DrawingLayer,
    private readonly hooks: InteractionHooks,
  ) {
    this.listen('pointerdown', (e) => this.down(e as PointerEvent))
    this.listen('pointermove', (e) => this.move(e as PointerEvent))
    this.listen('pointerup', (e) => this.up(e as PointerEvent))
    this.listen('dblclick', (e) => this.dblclick(e as MouseEvent))
    for (const type of ['mousedown', 'touchstart', 'touchmove']) {
      this.listen(type, (e) => {
        if (this.claimed) e.stopPropagation()
      })
    }
  }

  setSeries(series: ISeriesApi<SeriesType>): void {
    this.series = series
  }

  destroy(): void {
    for (const [type, fn] of this.listeners) this.el.removeEventListener(type, fn, true)
    this.listeners.length = 0
  }

  /** Abandons a drawing in progress. Returns true if there was one. */
  cancel(): boolean {
    if (this.state.mode === 'placing') {
      this.state = { mode: 'idle' }
      this.layer.setDraft(null)
      return true
    }
    if (this.state.mode === 'dragging') {
      this.state = { mode: 'idle' }
      this.layer.setPreview(null)
      this.release()
      return true
    }
    return false
  }

  private listen(type: string, fn: EventListener): void {
    this.el.addEventListener(type, fn, true)
    this.listeners.push([type, fn])
  }

  private point(e: MouseEvent): Pt | null {
    const rect = this.el.getBoundingClientRect()
    const p = { x: e.clientX - rect.left, y: e.clientY - rect.top }
    const pane = this.chart.paneSize(0)
    if (p.x < 0 || p.y < 0 || p.x > pane.width || p.y > pane.height) return null
    return p
  }

  /** Converts a pixel point to a chart anchor, snapped to the nearest bar. */
  private anchorAt(p: Pt): { anchor: Anchor; logical: number } | null {
    const raw = this.chart.timeScale().coordinateToLogical(p.x)
    let price: number | null = this.series.coordinateToPrice(p.y)
    if (raw == null || price == null) return null
    const logical = Math.round(raw)
    if (this.hooks.magnet()) {
      const bar = this.hooks.bars()[logical]
      if (bar) {
        let best = MAGNET_PX
        for (const level of [bar.open, bar.high, bar.low, bar.close]) {
          const y = this.series.priceToCoordinate(level)
          if (y != null && Math.abs(y - p.y) < best) {
            best = Math.abs(y - p.y)
            price = level
          }
        }
      }
    }
    return { anchor: { time: this.layer.axis.toTime(logical), price }, logical }
  }

  private claim(e: Event): void {
    this.claimed = true
    e.stopPropagation()
    e.preventDefault()
    this.chart.applyOptions({ handleScroll: false, handleScale: false })
  }

  private release(): void {
    this.claimed = false
    this.chart.applyOptions({ handleScroll: true, handleScale: true })
  }

  private down(e: PointerEvent): void {
    if (e.button !== 0) return
    const p = this.point(e)
    if (!p) return
    const tool = this.hooks.tool()

    if (tool !== 'cursor' || this.state.mode === 'placing') {
      const hit = this.anchorAt(p)
      if (!hit) return
      this.claim(e)
      this.place(tool === 'cursor' ? null : tool, hit.anchor, p)
      return
    }

    const hit = this.layer.pick(p)
    if (!hit) {
      this.hooks.onSelect(null)
      return
    }
    this.hooks.onSelect(hit.id)
    const drawing = this.layer.current(hit.id)
    const at = this.anchorAt(p)
    if (!drawing || !at || drawing.locked || this.hooks.locked()) return
    this.claim(e)
    this.el.setPointerCapture?.(e.pointerId)
    this.state = {
      mode: 'dragging',
      original: drawing,
      handle: hit.handle,
      start: { logical: at.logical, price: at.anchor.price },
      downAt: p,
      moved: false,
    }
  }

  /** A click while placing: start, add a point, or finish. */
  private place(tool: ToolKind | null, anchor: Anchor, p: Pt): void {
    if (this.state.mode !== 'placing') {
      if (!tool) return
      const info = toolInfo(tool)
      if (info.points === 1) {
        this.finish(this.oneClick(tool, anchor), p)
        return
      }
      this.state = { mode: 'placing', kind: tool, anchors: [anchor, anchor], downAt: p }
      this.showDraft()
      return
    }
    const s = this.state
    s.anchors[s.anchors.length - 1] = anchor
    s.downAt = p
    if (s.anchors.length >= toolInfo(s.kind).points) {
      this.finish(this.fromAnchors(s.kind, s.anchors), p)
    } else {
      s.anchors.push(anchor)
      this.showDraft()
    }
  }

  private oneClick(kind: ToolKind, a: Anchor): Drawing {
    if (kind === 'long' || kind === 'short') {
      const end = this.layer.axis.toTime(this.layer.axis.toLogical(a.time) + POSITION_BARS)
      const risk = a.price * POSITION_RISK
      const sign = kind === 'long' ? 1 : -1
      return this.fromAnchors(kind, [
        a,
        { time: end, price: a.price + sign * risk * 2 },
        { time: end, price: a.price - sign * risk },
      ])
    }
    return this.fromAnchors(kind, [a])
  }

  private fromAnchors(kind: ToolKind, anchors: Anchor[]): Drawing {
    const { color, width } = this.hooks.style()
    return { id: newId(), kind, anchors: anchors.map((a) => ({ ...a })), color, width }
  }

  private finish(d: Drawing, at: Pt): void {
    this.state = { mode: 'idle' }
    this.layer.setDraft(null)
    this.release()
    this.hooks.onCreate(d)
    this.hooks.onSelect(d.id)
    this.hooks.onToolDone()
    if (d.kind === 'text') this.hooks.onEditText(d, at)
  }

  private showDraft(): void {
    if (this.state.mode !== 'placing') return
    this.layer.setDraft(this.fromAnchors(this.state.kind, this.state.anchors))
  }

  private move(e: PointerEvent): void {
    const p = this.point(e)
    const s = this.state
    if (s.mode === 'placing') {
      const hit = p && this.anchorAt(p)
      if (!hit) return
      s.anchors[s.anchors.length - 1] = hit.anchor
      this.showDraft()
      return
    }
    if (s.mode === 'dragging') {
      if (!p) return
      if (!s.moved && Math.hypot(p.x - s.downAt.x, p.y - s.downAt.y) < DRAG_SLOP) return
      s.moved = true
      const at = this.anchorAt(p)
      if (at) this.layer.setPreview({ ...s.original, anchors: this.dragged(s, at) })
      return
    }
    this.hover(p)
  }

  private dragged(
    s: Extract<State, { mode: 'dragging' }>,
    at: { anchor: Anchor; logical: number },
  ): Anchor[] {
    const anchors = s.original.anchors.map((a) => ({ ...a }))
    const kind = s.original.kind
    if (s.handle === null) {
      // Move the whole drawing by whole bars and the price difference.
      const dl = at.logical - s.start.logical
      const dp = at.anchor.price - s.start.price
      return anchors.map((a) => ({
        time: this.layer.axis.toTime(Math.round(this.layer.axis.toLogical(a.time)) + dl),
        price: a.price + dp,
      }))
    }
    if ((kind === 'long' || kind === 'short') && s.handle > 0) {
      // Target and stop share the right edge.
      const idx = s.handle
      const target = anchors[idx]
      if (target) target.price = at.anchor.price
      for (const i of [1, 2]) {
        const a = anchors[i]
        if (a) a.time = at.anchor.time
      }
      return anchors
    }
    anchors[s.handle] = at.anchor
    return anchors
  }

  private hover(p: Pt | null): void {
    const tool = this.hooks.tool()
    if (tool !== 'cursor') {
      this.setCursor('crosshair')
      return
    }
    const hit = p ? this.layer.pick(p) : null
    const id = hit?.id ?? null
    if (id !== this.layer.hoverId) {
      this.layer.hoverId = id
      this.layer.refresh()
    }
    this.setCursor(hit ? (hit.handle !== null ? 'pointer' : 'move') : null)
  }

  private setCursor(cursor: string | null): void {
    if (cursor) this.el.dataset.cursor = cursor
    else delete this.el.dataset.cursor
  }

  private up(e: PointerEvent): void {
    const s = this.state
    if (s.mode === 'dragging') {
      this.el.releasePointerCapture?.(e.pointerId)
      this.state = { mode: 'idle' }
      const result = s.moved ? this.layer.current(s.original.id) : undefined
      this.layer.setPreview(null)
      this.release()
      if (result && result !== s.original) this.hooks.onCommit(result)
      return
    }
    if (s.mode === 'placing') {
      // Press, drag and release places the next point too.
      const p = this.point(e)
      if (p && s.downAt && Math.hypot(p.x - s.downAt.x, p.y - s.downAt.y) > DRAG_SLOP) {
        const hit = this.anchorAt(p)
        if (hit) this.place(null, hit.anchor, p)
      }
      if (this.state.mode === 'placing') this.state.downAt = null
      this.claimed = false
      return
    }
    if (this.claimed) this.release()
  }

  private dblclick(e: MouseEvent): void {
    const p = this.point(e)
    if (!p) return
    const hit = this.layer.pick(p)
    const d = hit && this.layer.current(hit.id)
    if (d?.kind === 'text') {
      e.stopPropagation()
      this.hooks.onEditText(d, p)
    }
  }
}

/** Visible logical range helper used by the controller and tests. */
export function asLogical(n: number): Logical {
  return n as Logical
}
