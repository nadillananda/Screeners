import { beforeEach, describe, expect, it } from 'vitest'
import type { Drawing } from './drawings/model'
import { useChartStore } from './store'

const d = (id: string): Drawing => ({
  id,
  kind: 'hline',
  anchors: [{ time: 1, price: 1 }],
  color: '#fff',
  width: 2,
})

describe('chart store', () => {
  beforeEach(() => {
    useChartStore.setState({ drawings: [], past: [], future: [], selectedId: null, pairId: 'x' })
  })

  it('undoes and redoes drawing changes', () => {
    const s = useChartStore.getState()
    s.addDrawing(d('a'))
    s.addDrawing(d('b'))
    s.removeDrawing('a')
    expect(useChartStore.getState().drawings.map((x) => x.id)).toEqual(['b'])
    useChartStore.getState().undo()
    expect(useChartStore.getState().drawings.map((x) => x.id)).toEqual(['a', 'b'])
    useChartStore.getState().redo()
    expect(useChartStore.getState().drawings.map((x) => x.id)).toEqual(['b'])
  })

  it('a new change clears the redo stack', () => {
    const s = useChartStore.getState()
    s.addDrawing(d('a'))
    useChartStore.getState().undo()
    useChartStore.getState().addDrawing(d('c'))
    expect(useChartStore.getState().future).toHaveLength(0)
  })

  it('restyling the selection is one undo step', () => {
    const s = useChartStore.getState()
    s.addDrawing(d('a'))
    useChartStore.getState().select('a')
    useChartStore.getState().setStyle({ color: '#f00' })
    expect(useChartStore.getState().drawings[0]?.color).toBe('#f00')
    useChartStore.getState().undo()
    expect(useChartStore.getState().drawings[0]?.color).toBe('#fff')
  })

  it('clamps indicator settings into range', () => {
    const s = useChartStore.getState()
    s.addIndicator('rsi')
    const rsi = useChartStore.getState().indicators.find((i) => i.kind === 'rsi')
    expect(rsi?.params.period).toBe(14)
    useChartStore.getState().updateIndicator(rsi?.id ?? '', { params: { period: 9999 } })
    const after = useChartStore.getState().indicators.find((i) => i.kind === 'rsi')
    expect(after?.params.period).toBe(200)
  })
})
