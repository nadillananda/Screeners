import { describe, expect, it } from 'vitest'
import { EMPTY_LAYOUT } from './layout'
import { shownFields, useScreenerStore } from './store'

describe('columns sent to the server', () => {
  it('lists the field columns on screen, sorted', () => {
    const all = shownFields(EMPTY_LAYOUT)
    expect(all).toContain('rsi14')
    expect(all).toEqual([...all].sort())
    expect(shownFields({ ...EMPTY_LAYOUT, hidden: ['rsi14'] })).not.toContain('rsi14')
  })

  it('keeps the same screen when a column moves, and changes it when one hides', () => {
    const before = useScreenerStore.getState().screen
    useScreenerStore.getState().moveColumn('rsi14', 0)
    expect(useScreenerStore.getState().screen).toBe(before)
    useScreenerStore.getState().toggleColumn('rsi14')
    const after = useScreenerStore.getState().screen
    expect(after).not.toBe(before)
    expect(after.columns).not.toContain('rsi14')
  })
})
