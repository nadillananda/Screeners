import { describe, expect, it } from 'vitest'
import { channelOffset, type Drawing, fibPrice, riskReward } from './model'
import { buildShape, distToSegment, hitShape, rayEnd, type ShapeContext } from './shapes'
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
})
