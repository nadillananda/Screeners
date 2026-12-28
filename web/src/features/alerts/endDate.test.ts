import { describe, expect, it } from 'vitest'
import { fromLocalInput, pausedLabel, toLocalInput } from './endDate'

describe('alert end dates', () => {
  it('round-trips through the date input', () => {
    const iso = new Date(2027, 0, 31, 18, 5).toISOString()
    expect(toLocalInput(iso)).toBe('2027-01-31T18:05')
    expect(fromLocalInput('2027-01-31T18:05')).toBe(iso)
  })

  it('treats empty and broken values as no date', () => {
    expect(toLocalInput(null)).toBe('')
    expect(toLocalInput('nope')).toBe('')
    expect(fromLocalInput('')).toBeNull()
    expect(fromLocalInput('nope')).toBeNull()
  })

  it('says why an alert is paused', () => {
    expect(pausedLabel('fired')).toBe('Fired, now paused')
    expect(pausedLabel('ended')).toBe('Ended')
    expect(pausedLabel(null)).toBe('Paused')
  })
})
