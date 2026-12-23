import { describe, expect, it } from 'vitest'
import { countUnread, describeEvent, fromLive } from './store'

describe('alert events', () => {
  const live = {
    alert_id: 'a1',
    screen_name: 'Oversold',
    pair_id: 'binance:SOL-USDT',
    kind: 'enter' as const,
    price: 123.4,
    at: Date.parse('2026-12-23T10:00:00Z'),
  }

  it('turns a live event into a list entry', () => {
    const info = fromLive(live)
    expect(info.created_at).toBe('2026-12-23T10:00:00.000Z')
    expect(info.kind).toBe('enter')
    expect(describeEvent(info)).toBe('SOL/USDT entered “Oversold”')
    expect(describeEvent({ ...info, kind: 'leave' })).toBe('SOL/USDT left “Oversold”')
  })

  it('counts events newer than the last visit', () => {
    const events = [fromLive(live), fromLive({ ...live, at: live.at - 60_000 })]
    expect(countUnread(events, live.at - 30_000)).toBe(1)
    expect(countUnread(events, 0)).toBe(2)
  })
})
