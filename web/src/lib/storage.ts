/**
 * Browser storage for per-viewer conveniences (chart settings, drawings,
 * watchlist). Every access is guarded: storage can be missing or blocked in
 * private windows, and the app must work without it.
 */
export function load<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key)
    return raw == null ? fallback : (JSON.parse(raw) as T)
  } catch {
    return fallback
  }
}

export function remove(key: string): void {
  try {
    localStorage.removeItem(key)
  } catch {
    // Storage blocked: nothing was saved either.
  }
}

export function save(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value))
  } catch {
    // Quota exceeded or storage blocked: keep working for this visit.
  }
}
