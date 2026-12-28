import { describe, expect, it } from 'vitest'
import { Latency } from './latency'

describe('latency', () => {
  it('needs a pong before it measures anything', () => {
    const l = new Latency()
    l.observe(0, 100)
    expect(l.stats()).toBeNull()
  })

  it('corrects for the clock offset using the fastest pong', () => {
    const l = new Latency()
    // Server clock is 5 s ahead. A slow pong would suggest a different offset.
    l.pong(1000, 1400, 6300)
    l.pong(2000, 2020, 7010)
    for (let i = 0; i < 100; i++) l.observe(10_000 + i, 5_000 + i + 200 + (i >= 90 ? 800 : 0))
    const s = l.stats()
    expect(s?.offset).toBe(5000)
    expect(s?.rtt).toBe(20)
    expect(s?.p50).toBe(200)
    expect(s?.p95).toBe(1000)
  })

  it('drops samples outside a sane range', () => {
    const l = new Latency()
    l.pong(0, 10, 5)
    for (let i = 0; i < 20; i++) l.observe(0, 50)
    l.observe(0, 20 * 60_000)
    expect(l.stats()?.samples).toBe(20)
  })
})
