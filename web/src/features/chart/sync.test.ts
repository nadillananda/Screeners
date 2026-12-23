import { describe, expect, it } from 'vitest'
import { cleanDrawings, cleanPrefs } from './sync'

describe('chart data from the account', () => {
  it('keeps valid settings and drops the rest', () => {
    expect(
      cleanPrefs({
        interval: '4h',
        chartType: 'nope',
        scaleMode: 'log',
        magnet: 'yes',
        style: { color: '#ff0000', width: 9 },
        indicators: [
          { id: 'a', kind: 'ema', params: { period: 9999 }, color: 'red', visible: false },
          { id: 'b', kind: 'not-real' },
          'junk',
        ],
      }),
    ).toMatchObject({
      interval: '4h',
      scaleMode: 'log',
      style: { color: '#ff0000', width: 4 },
      indicators: [{ id: 'a', kind: 'ema', color: '#4c9dff', visible: false }],
    })
    expect(cleanPrefs(null)).toEqual({})
  })

  it('clamps indicator settings into range', () => {
    const prefs = cleanPrefs({ indicators: [{ id: 'a', kind: 'ema', params: { period: 9999 } }] })
    const period = prefs.indicators?.[0]?.params.period ?? 0
    expect(period).toBeLessThan(9999)
  })

  it('keeps well-formed drawings only', () => {
    const good = {
      id: 'x',
      kind: 'trend',
      anchors: [{ time: 1, price: 2 }],
      color: '#fff',
      width: 2,
    }
    const out = cleanDrawings([
      good,
      { ...good, id: 'y', kind: 'laser' },
      { ...good, id: 'z', anchors: [{ time: 'soon', price: 2 }] },
      { ...good, id: 'w', text: 'note', locked: true, width: 99 },
    ])
    expect(out?.map((d) => d.id)).toEqual(['x', 'w'])
    expect(out?.[1]).toMatchObject({ text: 'note', locked: true, width: 4 })
    expect(cleanDrawings({})).toBeNull()
  })
})
