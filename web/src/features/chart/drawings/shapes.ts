/**
 * Turns a drawing into pixel-space primitives. The same shape is used to
 * paint the drawing and to hit-test the pointer, so what you see is exactly
 * what you can grab.
 */
import type { Bar } from '../types'
import {
  type Anchor,
  anchoredVwap,
  channelOffset,
  type Drawing,
  FIB_EXT_LEVELS,
  FIB_LEVELS,
  fibExtPrice,
  fibPrice,
  linearFit,
  riskReward,
} from './model'

export interface Pt {
  x: number
  y: number
}

export interface Line {
  a: Pt
  b: Pt
  color: string
  width: number
  dash?: number[]
  alpha?: number
}

export interface Box {
  x: number
  y: number
  w: number
  h: number
  fill?: string
  stroke?: string
  alpha?: number
  /** Filled polygon instead of a rectangle (channel fill). */
  poly?: Pt[]
}

export interface Label {
  x: number
  y: number
  text: string
  color: string
  bg?: string
  align: CanvasTextAlign
  baseline: CanvasTextBaseline
}

export interface Shape {
  lines: Line[]
  boxes: Box[]
  labels: Label[]
  /** Index i drags anchor i. */
  handles: Pt[]
  /** Body hit areas for selecting and moving the whole drawing. */
  hitLines: [Pt, Pt][]
  hitBoxes: Box[]
  hitPolys: Pt[][]
}

export interface ShapeContext {
  toPt(a: Anchor): Pt
  width: number
  height: number
  formatPrice(price: number): string
  barsBetween(a: number, b: number): number
  formatSpan(seconds: number): string
  colors: { text: string; up: string; down: string; labelBg: string }
  /** The bars on the chart, oldest first. */
  bars: readonly Bar[]
  /** Bar time to the chart's bar index (fractional between bars) and back. */
  logical(time: number): number
  timeAt(logical: number): number
}

const HANDLE_HIT = 7
const LINE_HIT = 6

function empty(): Shape {
  return { lines: [], boxes: [], labels: [], handles: [], hitLines: [], hitBoxes: [], hitPolys: [] }
}

/** Even-odd rule: is `p` inside the polygon? */
export function inPolygon(p: Pt, poly: readonly Pt[]): boolean {
  let inside = false
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const a = poly[i] as Pt
    const b = poly[j] as Pt
    if (a.y > p.y !== b.y > p.y && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x) {
      inside = !inside
    }
  }
  return inside
}

/** Point where the ray from `a` through `b` leaves the box [0,w] x [0,h]. */
export function rayEnd(a: Pt, b: Pt, w: number, h: number): Pt {
  const dx = b.x - a.x
  const dy = b.y - a.y
  if (dx === 0 && dy === 0) return b
  let t = Number.POSITIVE_INFINITY
  if (dx > 0) t = Math.min(t, (w - a.x) / dx)
  if (dx < 0) t = Math.min(t, -a.x / dx)
  if (dy > 0) t = Math.min(t, (h - a.y) / dy)
  if (dy < 0) t = Math.min(t, -a.y / dy)
  // If `a` is outside the box, still reach well past the edge.
  if (!Number.isFinite(t) || t < 1) t = Math.max(1, (w + h) / Math.hypot(dx, dy))
  return { x: a.x + dx * t, y: a.y + dy * t }
}

export function distToSegment(p: Pt, a: Pt, b: Pt): number {
  const dx = b.x - a.x
  const dy = b.y - a.y
  const len2 = dx * dx + dy * dy
  const t = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2))
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy))
}

function inBox(p: Pt, b: Box): boolean {
  const x0 = Math.min(b.x, b.x + b.w)
  const x1 = Math.max(b.x, b.x + b.w)
  const y0 = Math.min(b.y, b.y + b.h)
  const y1 = Math.max(b.y, b.y + b.h)
  return p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1
}

function boxFrom(a: Pt, b: Pt): Box {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(b.x - a.x),
    h: Math.abs(b.y - a.y),
  }
}

function pct(from: number, to: number): string {
  if (from === 0) return '0%'
  const v = ((to - from) / from) * 100
  return `${v >= 0 ? '+' : ''}${v.toFixed(2)}%`
}

/** Returns which handle (or the body) is under `p`, or null. */
export function hitShape(shape: Shape, p: Pt): { handle: number | null } | null {
  const h = shape.handles.findIndex((q) => Math.hypot(q.x - p.x, q.y - p.y) <= HANDLE_HIT)
  if (h >= 0) return { handle: h }
  if (shape.hitLines.some(([a, b]) => distToSegment(p, a, b) <= LINE_HIT)) return { handle: null }
  if (shape.hitBoxes.some((b) => inBox(p, b))) return { handle: null }
  if (shape.hitPolys.some((poly) => inPolygon(p, poly))) return { handle: null }
  return null
}

export function buildShape(d: Drawing, ctx: ShapeContext): Shape {
  const s = empty()
  const pts = d.anchors.map((a) => ctx.toPt(a))
  const [a, b, c] = pts
  const line = (p: Pt, q: Pt, extra: Partial<Line> = {}) =>
    s.lines.push({ a: p, b: q, color: d.color, width: d.width, ...extra })
  if (!a) return s
  s.handles = pts.slice()

  switch (d.kind) {
    case 'trend':
      if (!b) break
      line(a, b)
      s.hitLines.push([a, b])
      break

    case 'ray': {
      if (!b) break
      const end = rayEnd(a, b, ctx.width, ctx.height)
      line(a, end)
      s.hitLines.push([a, end])
      break
    }

    case 'extended': {
      if (!b) break
      const p = rayEnd(b, a, ctx.width, ctx.height)
      const q = rayEnd(a, b, ctx.width, ctx.height)
      line(p, q)
      s.hitLines.push([p, q])
      break
    }

    case 'hline': {
      const p = { x: 0, y: a.y }
      const q = { x: ctx.width, y: a.y }
      line(p, q)
      s.hitLines.push([p, q])
      s.labels.push(
        label(
          ctx.width - 6,
          a.y - 4,
          ctx.formatPrice(d.anchors[0]?.price ?? 0),
          d.color,
          'right',
          'bottom',
        ),
      )
      break
    }

    case 'hray': {
      const q = { x: Math.max(ctx.width, a.x), y: a.y }
      line(a, q)
      s.hitLines.push([a, q])
      s.labels.push(
        label(
          a.x + 6,
          a.y - 4,
          ctx.formatPrice(d.anchors[0]?.price ?? 0),
          d.color,
          'left',
          'bottom',
        ),
      )
      break
    }

    case 'vline': {
      const p = { x: a.x, y: 0 }
      const q = { x: a.x, y: ctx.height }
      line(p, q)
      s.hitLines.push([p, q])
      break
    }

    case 'arrow': {
      if (!b) break
      line(a, b)
      s.hitLines.push([a, b])
      const angle = Math.atan2(b.y - a.y, b.x - a.x)
      const size = 10 + d.width * 2
      for (const turn of [Math.PI * 0.85, -Math.PI * 0.85]) {
        line(b, { x: b.x + size * Math.cos(angle + turn), y: b.y + size * Math.sin(angle + turn) })
      }
      break
    }

    case 'cross': {
      const h: [Pt, Pt] = [
        { x: 0, y: a.y },
        { x: ctx.width, y: a.y },
      ]
      const v: [Pt, Pt] = [
        { x: a.x, y: 0 },
        { x: a.x, y: ctx.height },
      ]
      line(...h)
      line(...v)
      s.hitLines.push(h, v)
      s.labels.push(
        label(
          ctx.width - 6,
          a.y - 4,
          ctx.formatPrice(d.anchors[0]?.price ?? 0),
          d.color,
          'right',
          'bottom',
        ),
      )
      break
    }

    case 'regression': {
      if (!b) break
      const [p0, p1] = d.anchors as [Anchor, Anchor]
      const t0 = Math.min(p0.time, p1.time)
      const t1 = Math.max(p0.time, p1.time)
      const fit = linearFit(
        ctx.bars
          .filter((bar) => bar.time >= t0 && bar.time <= t1)
          .map((bar) => ({ x: ctx.logical(bar.time), y: bar.close })),
      )
      if (!fit) {
        line(a, b, { dash: [4, 4] })
        s.hitLines.push([a, b])
        break
      }
      const at = (t: number, off: number) =>
        ctx.toPt({ time: t, price: fit.intercept + fit.slope * ctx.logical(t) + off })
      const band = 2 * fit.stdev
      const c0 = at(t0, 0)
      const c1 = at(t1, 0)
      const u0 = at(t0, band)
      const u1 = at(t1, band)
      const l0 = at(t0, -band)
      const l1 = at(t1, -band)
      line(c0, c1, { dash: [6, 4] })
      line(u0, u1)
      line(l0, l1)
      s.boxes.push({ x: 0, y: 0, w: 0, h: 0, fill: d.color, alpha: 0.08, poly: [u0, u1, l1, l0] })
      s.hitLines.push([c0, c1], [u0, u1], [l0, l1])
      s.hitPolys.push([u0, u1, l1, l0])
      s.handles = p0.time <= p1.time ? [c0, c1] : [c1, c0]
      break
    }

    case 'pitchfork': {
      if (!b) break
      if (!c) {
        line(a, b, { dash: [4, 4], width: 1 })
        break
      }
      const m = mid(b, c)
      const dir = { x: m.x - a.x, y: m.y - a.y }
      const far = (p: Pt) => rayEnd(p, { x: p.x + dir.x, y: p.y + dir.y }, ctx.width, ctx.height)
      const mEnd = far(a)
      const bEnd = far(b)
      const cEnd = far(c)
      line(a, mEnd)
      line(b, bEnd)
      line(c, cEnd)
      line(b, c, { dash: [4, 4], width: 1, alpha: 0.7 })
      s.boxes.push({ x: 0, y: 0, w: 0, h: 0, fill: d.color, alpha: 0.07, poly: [b, bEnd, cEnd, c] })
      s.hitLines.push([a, mEnd], [b, bEnd], [c, cEnd])
      break
    }

    case 'ellipse': {
      if (!b) break
      const cx = (a.x + b.x) / 2
      const cy = (a.y + b.y) / 2
      const rx = Math.abs(b.x - a.x) / 2
      const ry = Math.abs(b.y - a.y) / 2
      const poly: Pt[] = Array.from({ length: 48 }, (_, i) => {
        const t = (i / 48) * Math.PI * 2
        return { x: cx + rx * Math.cos(t), y: cy + ry * Math.sin(t) }
      })
      poly.forEach((p, i) => {
        line(p, poly[(i + 1) % poly.length] as Pt, { width: d.width })
      })
      s.boxes.push({ x: 0, y: 0, w: 0, h: 0, fill: d.color, alpha: 0.12, poly })
      s.hitPolys.push(poly)
      break
    }

    case 'triangle': {
      if (!b) break
      if (!c) {
        line(a, b)
        s.hitLines.push([a, b])
        break
      }
      line(a, b)
      line(b, c)
      line(c, a)
      s.boxes.push({ x: 0, y: 0, w: 0, h: 0, fill: d.color, alpha: 0.12, poly: [a, b, c] })
      s.hitLines.push([a, b], [b, c], [c, a])
      s.hitPolys.push([a, b, c])
      break
    }

    case 'rect': {
      if (!b) break
      const box = boxFrom(a, b)
      s.boxes.push({ ...box, fill: d.color, alpha: 0.12, stroke: d.color })
      s.hitBoxes.push(box)
      break
    }

    case 'channel': {
      if (!b) break
      line(a, b)
      s.hitLines.push([a, b])
      const [aa, ba, ca] = d.anchors
      if (!c || !aa || !ba || !ca) break
      const off = channelOffset(aa, ba, ca)
      const a2 = ctx.toPt({ time: aa.time, price: aa.price + off })
      const b2 = ctx.toPt({ time: ba.time, price: ba.price + off })
      line(a2, b2)
      s.hitLines.push([a2, b2])
      line(mid(a, a2), mid(b, b2), { dash: [4, 4], width: 1, alpha: 0.7 })
      s.boxes.push(polyBox(a, b, a2, b2, d.color))
      // The third handle sits on the second line, under the third anchor.
      s.handles[2] = c
      break
    }

    case 'fib': {
      if (!b) break
      const [start, end] = d.anchors as [Anchor, Anchor]
      const x0 = Math.min(a.x, b.x)
      // Keep levels long enough to read even when the swing is narrow.
      const x1 = Math.max(a.x, b.x, x0 + 120)
      for (const level of FIB_LEVELS) {
        const price = fibPrice(start.price, end.price, level)
        const y = ctx.toPt({ time: end.time, price }).y
        const strong = level === 0 || level === 1 || level === 0.5 || level === 0.618
        line({ x: x0, y }, { x: x1, y }, { width: 1, alpha: strong ? 0.95 : 0.6 })
        s.hitLines.push([
          { x: x0, y },
          { x: x1, y },
        ])
        s.labels.push(
          label(x0 - 6, y, `${level} · ${ctx.formatPrice(price)}`, d.color, 'right', 'middle'),
        )
      }
      const y0 = ctx.toPt({ time: end.time, price: fibPrice(start.price, end.price, 0) }).y
      const y1 = ctx.toPt({ time: end.time, price: fibPrice(start.price, end.price, 1) }).y
      s.boxes.push({
        x: x0,
        y: Math.min(y0, y1),
        w: x1 - x0,
        h: Math.abs(y1 - y0),
        fill: d.color,
        alpha: 0.06,
      })
      line(a, b, { dash: [4, 4], width: 1, alpha: 0.6 })
      break
    }

    case 'fibext': {
      if (!b) break
      line(a, b, { dash: [4, 4], width: 1, alpha: 0.6 })
      if (!c) break
      line(b, c, { dash: [4, 4], width: 1, alpha: 0.6 })
      const [start, end, pullback] = d.anchors as [Anchor, Anchor, Anchor]
      const x0 = c.x
      const x1 = c.x + Math.max(120, Math.abs(b.x - a.x))
      for (const level of FIB_EXT_LEVELS) {
        const price = fibExtPrice(start.price, end.price, pullback.price, level)
        const y = ctx.toPt({ time: pullback.time, price }).y
        const strong = level === 1 || level === 1.618
        line({ x: x0, y }, { x: x1, y }, { width: 1, alpha: strong ? 0.95 : 0.6 })
        s.hitLines.push([
          { x: x0, y },
          { x: x1, y },
        ])
        s.labels.push(
          label(x1 + 6, y, `${level} · ${ctx.formatPrice(price)}`, d.color, 'left', 'middle'),
        )
      }
      break
    }

    case 'avwap': {
      const first = Math.max(0, Math.round(ctx.logical(d.anchors[0]?.time ?? 0)))
      const values = anchoredVwap(ctx.bars, first)
      const pts = values.map((price, k) =>
        ctx.toPt({ time: (ctx.bars[first + k] as Bar).time, price }),
      )
      for (let k = 1; k < pts.length; k++) {
        const p = pts[k - 1] as Pt
        const q = pts[k] as Pt
        line(p, q)
        s.hitLines.push([p, q])
      }
      const head = pts[0]
      const tail = pts[pts.length - 1]
      if (head) s.handles = [head]
      if (tail && values.length > 0) {
        const last = values[values.length - 1] as number
        s.labels.push(
          label(tail.x + 6, tail.y, `AVWAP ${ctx.formatPrice(last)}`, d.color, 'left', 'middle'),
        )
      }
      break
    }

    case 'pricelabel': {
      const text = ctx.formatPrice(d.anchors[0]?.price ?? 0)
      const box = { x: a.x + 14, y: a.y - 32, w: text.length * 7.2 + 16, h: 20 }
      line(a, { x: box.x, y: box.y + box.h }, { width: 1 })
      s.labels.push(label(box.x, box.y + box.h / 2, text, '#ffffff', 'left', 'middle', d.color))
      s.hitBoxes.push(box)
      break
    }

    case 'measure': {
      if (!b) break
      const [p0, p1] = d.anchors as [Anchor, Anchor]
      const up = p1.price >= p0.price
      const color = up ? ctx.colors.up : ctx.colors.down
      const box = boxFrom(a, b)
      s.boxes.push({ ...box, fill: color, alpha: 0.14, stroke: color })
      s.hitBoxes.push(box)
      line({ x: a.x, y: a.y }, { x: b.x, y: b.y }, { color, width: 1, dash: [4, 4] })
      const bars = ctx.barsBetween(p0.time, p1.time)
      const diff = p1.price - p0.price
      const text = `${diff >= 0 ? '+' : ''}${ctx.formatPrice(diff)} (${pct(p0.price, p1.price)}) · ${bars} bars · ${ctx.formatSpan(Math.abs(p1.time - p0.time))}`
      const ly = up ? box.y - 6 : box.y + box.h + 6
      s.labels.push(
        label(box.x + box.w / 2, ly, text, '#ffffff', 'center', up ? 'bottom' : 'top', color),
      )
      break
    }

    case 'long':
    case 'short': {
      const [entry, target, stop] = d.anchors
      if (!b || !c || !entry || !target || !stop) break
      const right = Math.max(b.x, a.x + 24)
      const profit = boxFrom({ x: a.x, y: a.y }, { x: right, y: b.y })
      const loss = boxFrom({ x: a.x, y: a.y }, { x: right, y: c.y })
      s.boxes.push({ ...profit, fill: ctx.colors.up, alpha: 0.18 })
      s.boxes.push({ ...loss, fill: ctx.colors.down, alpha: 0.18 })
      s.hitBoxes.push(profit, loss)
      line({ x: a.x, y: a.y }, { x: right, y: a.y }, { color: ctx.colors.text, width: 1 })
      const rr = riskReward(entry.price, target.price, stop.price)
      const cx = (a.x + right) / 2
      s.labels.push(
        label(
          cx,
          b.y - 4,
          `Target ${ctx.formatPrice(target.price)} (${pct(entry.price, target.price)})`,
          '#ffffff',
          'center',
          b.y < a.y ? 'bottom' : 'top',
          ctx.colors.up,
        ),
        label(
          cx,
          c.y + 4,
          `Stop ${ctx.formatPrice(stop.price)} (${pct(entry.price, stop.price)})`,
          '#ffffff',
          'center',
          c.y > a.y ? 'top' : 'bottom',
          ctx.colors.down,
        ),
        label(
          right + 6,
          a.y,
          `${d.kind === 'long' ? 'Long' : 'Short'} · R:R ${rr == null ? '–' : rr.toFixed(2)}`,
          ctx.colors.text,
          'left',
          'middle',
          ctx.colors.labelBg,
        ),
      )
      // Handles: entry on the left edge, target and stop on the right edge.
      s.handles = [a, { x: right, y: b.y }, { x: right, y: c.y }]
      break
    }

    case 'text': {
      const text = d.text?.trim() || 'Note'
      const w = text.length * 7.2 + 16
      s.labels.push(label(a.x, a.y, text, '#ffffff', 'left', 'middle', d.color))
      s.hitBoxes.push({ x: a.x - 4, y: a.y - 12, w: w + 8, h: 24 })
      break
    }
  }
  return s
}

function label(
  x: number,
  y: number,
  text: string,
  color: string,
  align: CanvasTextAlign,
  baseline: CanvasTextBaseline,
  bg?: string,
): Label {
  return { x, y, text, color, align, baseline, bg }
}

function mid(p: Pt, q: Pt): Pt {
  return { x: (p.x + q.x) / 2, y: (p.y + q.y) / 2 }
}

/** Channel fill between the two lines. */
function polyBox(a: Pt, b: Pt, a2: Pt, b2: Pt, color: string): Box {
  return { x: 0, y: 0, w: 0, h: 0, fill: color, alpha: 0.08, poly: [a, b, b2, a2] }
}
