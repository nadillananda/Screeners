/** `YYYY-MM-DDTHH:mm` in local time, for a `datetime-local` input. */
export function toLocalInput(iso: string | null): string {
  if (!iso) return ''
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return ''
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`
}

/** A `datetime-local` value as an RFC 3339 time, or `null` when empty or invalid. */
export function fromLocalInput(value: string): string | null {
  if (!value) return null
  const d = new Date(value)
  return Number.isNaN(d.getTime()) ? null : d.toISOString()
}

/** What the alert card's tag says about a paused alert. */
export function pausedLabel(reason: 'fired' | 'ended' | null): string {
  if (reason === 'fired') return 'Fired, now paused'
  if (reason === 'ended') return 'Ended'
  return 'Paused'
}
