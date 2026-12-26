import { describe, expect, it } from 'vitest'
import {
  anchoredVwap,
  channelOffset,
  type Drawing,
  fibExtPrice,
  fibPrice,
  linearFit,
  riskReward,
} from './model'
import { buildShape, distToSegment, hitShape, inPolygon, rayEnd, type ShapeContext } from './shapes'
import { TimeAxis } from './timeAxis'

describe('TimeAxis', () => {
  const axis = new TimeAxis([100, 160, 220, 400], 60)

  it('maps bar times to indexes and back', () => {
    expect(axis.toLogical(160)).toBe(1)
    expect(axis.toTime(2)).toBe(220)
    expect(axis.toLogical(310)).toBeCloseTo(2.5)
  })

  it('steps by the interval past both ends', () => {
    expect(axis.toLogical(520)).toBe(5)
    expect(axis.toTime(5)).toBe(520)
    expect(axis.toLogical(40)).toBe(-1)
    expect(axis.toTime(-1)).toBe(40)
  })

  it('counts bars between times', () => {
    expect(axis.barsBetween(100, 400)).toBe(3)
  })
})

describe('model math', () => {
  it('fib levels run from the swing end (0) to the swing start (1)', () => {
    expect(fibPrice(100, 200, 0)).toBe(200)
    expect(fibPrice(100, 200, 1)).toBe(100)
    expect(fibPrice(100, 200, 0.618)).toBeCloseTo(138.2)
  })

  it('channel offset passes through the third point', () => {
    const off = channelOffset(
      { time: 0, price: 10 },
      { time: 10, price: 20 },
      { time: 5, price: 25 },
    )
    expect(off).toBe(10)
  })

  it('reward to risk', () => {
    expect(riskReward(100, 110, 95)).toBe(2)
    expect(riskReward(100, 110, 100)).toBeNull()
  })
})

describe('geometry', () => {
  it('extends a ray to the edge of the view', () => {
    expect(rayEnd({ x: 10, y: 10 }, { x: 20, y: 20 }, 100, 100)).toEqual({ x: 100, y: 100 })
  })

  it('measures distance to a segment', () => {
    expect(distToSegment({ x: 5, y: 5 }, { x: 0, y: 0 }, { x: 10, y: 0 })).toBe(5)
    expect(distToSegment({ x: 15, y: 0 }, { x: 0, y: 0 }, { x: 10, y: 0 })).toBe(5)
  })
})

describe('shapes and hit testing', () => {
  // x = time, y = 1000 - price
  const ctx: ShapeContext = {
    toPt: (a) => ({ x: a.time, y: 1000 - a.price }),
    width: 800,
    height: 600,
    formatPrice: (p) => p.toFixed(2),
    barsBetween: (a, b) => Math.abs(b - a) / 10,
    formatSpan: (s) => `${s}s`,
    colors: { text: '#fff', up: '#0f0', down: '#f00', labelBg: '#000' },
    // Ten bars, one every 10 time units, closing 100, 102, ... 118.
    bars: Array.from({ length: 10 }, (_, i) => ({
      time: i * 10,
      open: 100 + 2 * i,
      high: 101 + 2 * i,
      low: 99 + 2 * i,
      close: 100 + 2 * i,
      volume: 1,
    })),
    logical: (t) => t / 10,
    timeAt: (l) => l * 10,
  }
  const drawing = (kind: Drawing['kind'], anchors: Drawing['anchors'], text?: string): Drawing => ({
    id: 'd',
    kind,
    anchors,
    color: '#4c9dff',
    width: 2,
    text,
  })

  it('trend line: handles first, then the body', () => {
    const shape = buildShape(
      drawing('trend', [
        { time: 100, price: 900 },
        { time: 300, price: 700 },
      ]),
      ctx,
    )
    expect(hitShape(shape, { x: 101, y: 101 })).toEqual({ handle: 0 })
    expect(hitShape(shape, { x: 200, y: 203 })).toEqual({ handle: null })
    expect(hitShape(shape, { x: 200, y: 260 })).toBeNull()
  })

  it('horizontal line spans the whole width', () => {
    const shape = buildShape(drawing('hline', [{ time: 100, price: 500 }]), ctx)
    expect(hitShape(shape, { x: 790, y: 500 })).toEqual({ handle: null })
    expect(shape.labels[0]?.text).toBe('500.00')
  })

  it('long position puts target and stop handles on the right edge', () => {
    const shape = buildShape(
      drawing('long', [
        { time: 100, price: 500 },
        { time: 300, price: 520 },
        { time: 300, price: 490 },
      ]),
      ctx,
    )
    expect(shape.handles).toEqual([
      { x: 100, y: 500 },
      { x: 300, y: 480 },
      { x: 300, y: 510 },
    ])
    expect(shape.labels.some((l) => l.text.includes('R:R 2.00'))).toBe(true)
    expect(hitShape(shape, { x: 200, y: 490 })).toEqual({ handle: null })
  })

  it('measure shows change, percent and bar count', () => {
    const shape = buildShape(
      drawing('measure', [
        { time: 100, price: 100 },
        { time: 200, price: 110 },
      ]),
      ctx,
    )
    expect(shape.labels[0]?.text).toBe('+10.00 (+10.00%) · 10 bars · 100s')
  })

  it('text notes are clickable over their label', () => {
    const shape = buildShape(drawing('text', [{ time: 100, price: 500 }], 'Breakout'), ctx)
    expect(hitShape(shape, { x: 130, y: 505 })).toEqual({ handle: null })
  })

  it('channel has a third handle on the parallel line', () => {
    const shape = buildShape(
      drawing('channel', [
        { time: 100, price: 500 },
        { time: 300, price: 600 },
        { time: 200, price: 450 },
      ]),
      ctx,
    )
    expect(shape.handles[2]).toEqual({ x: 200, y: 550 })
    expect(shape.hitLines).toHaveLength(2)
  })

  it('arrow has a head at its tip', () => {
    const shape = buildShape(
      drawing('arrow', [
        { time: 100, price: 500 },
        { time: 300, price: 500 },
      ]),
      ctx,
    )
    expect(shape.lines).toHaveLength(3)
    expect(shape.lines.slice(1).every((l) => l.a.x === 300 && l.b.x < 300)).toBe(true)
  })

  it('triangle and ellipse are clickable inside', () => {
    const tri = buildShape(
      drawing('triangle', [
        { time: 100, price: 500 },
        { time: 300, price: 500 },
        { time: 200, price: 700 },
      ]),
      ctx,
    )
    expect(hitShape(tri, { x: 200, y: 450 })).toEqual({ handle: null })
    expect(hitShape(tri, { x: 120, y: 330 })).toBeNull()
    const ell = buildShape(
      drawing('ellipse', [
        { time: 100, price: 600 },
        { time: 300, price: 400 },
      ]),
      ctx,
    )
    expect(hitShape(ell, { x: 200, y: 500 })).toEqual({ handle: null })
    // The box corner is outside the ellipse.
    expect(hitShape(ell, { x: 108, y: 408 })).toBeNull()
  })

  it('fib extension repeats the first swing from the pullback', () => {
    expect(fibExtPrice(100, 200, 150, 1)).toBe(250)
    expect(fibExtPrice(100, 200, 150, 1.618)).toBeCloseTo(311.8)
    const shape = buildShape(
      drawing('fibext', [
        { time: 100, price: 100 },
        { time: 200, price: 200 },
        { time: 300, price: 150 },
      ]),
      ctx,
    )
    expect(shape.labels.map((l) => l.text)).toContain('1 · 250.00')
  })

  it('regression channel fits the closes between its anchors', () => {
    const fit = linearFit([
      { x: 0, y: 1 },
      { x: 1, y: 3 },
      { x: 2, y: 5 },
    ])
    expect(fit?.slope).toBeCloseTo(2)
    expect(fit?.intercept).toBeCloseTo(1)
    expect(fit?.stdev).toBeCloseTo(0)
    expect(linearFit([{ x: 1, y: 1 }])).toBeNull()
    // Closes rise 2 per bar, so the center line runs from 100 to 118.
    const shape = buildShape(
      drawing('regression', [
        { time: 0, price: 0 },
        { time: 90, price: 0 },
      ]),
      ctx,
    )
    expect(shape.handles).toEqual([
      { x: 0, y: 900 },
      { x: 90, y: 882 },
    ])
  })

  it('anchored VWAP starts at its bar', () => {
    expect(anchoredVwap(ctx.bars, 8)).toEqual([116, 117])
    const shape = buildShape(drawing('avwap', [{ time: 80, price: 0 }]), ctx)
    expect(shape.handles).toEqual([{ x: 80, y: 884 }])
    expect(shape.labels[0]?.text).toBe('AVWAP 117.00')
  })

  it('price labels and cross lines show the price', () => {
    const tag = buildShape(drawing('pricelabel', [{ time: 100, price: 500 }]), ctx)
    expect(tag.labels[0]?.text).toBe('500.00')
    expect(hitShape(tag, { x: 125, y: 478 })).toEqual({ handle: null })
    const cross = buildShape(drawing('cross', [{ time: 100, price: 500 }]), ctx)
    expect(cross.hitLines).toHaveLength(2)
    expect(hitShape(cross, { x: 100, y: 100 })).toEqual({ handle: null })
  })

  it('point in polygon', () => {
    const square = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
      { x: 0, y: 10 },
    ]
    expect(inPolygon({ x: 5, y: 5 }, square)).toBe(true)
    expect(inPolygon({ x: 15, y: 5 }, square)).toBe(false)
  })
})
