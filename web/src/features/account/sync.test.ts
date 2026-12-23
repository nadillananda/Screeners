import { describe, expect, it } from 'vitest'
import { mergeWatchlist } from './sync'

describe('watchlist merge on sign-in', () => {
  it('keeps the account order and adds what only this browser had', () => {
    expect(mergeWatchlist(['a', 'b'], ['b', 'c'], 10)).toEqual(['a', 'b', 'c'])
  })

  it('ignores junk from the server and caps the size', () => {
    expect(mergeWatchlist({ nope: 1 }, ['x'], 10)).toEqual(['x'])
    expect(mergeWatchlist([1, 'a', null, 'y'.repeat(65)], [], 10)).toEqual(['a'])
    expect(mergeWatchlist(['a', 'b', 'c'], ['d'], 2)).toEqual(['a', 'b'])
  })
})
