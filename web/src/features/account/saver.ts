import { userData } from '../../lib/api'

export interface Saver {
  save: (value: unknown) => void
  cancel: () => void
}

/**
 * Saves one synced document a moment after the last change, so dragging a
 * drawing or a column edge sends one request, not hundreds. Failures are
 * dropped: the copy in this browser is still there and the next change
 * tries again.
 */
export function makeSaver(key: string, opts: { wait?: number; removeWhenEmpty?: boolean } = {}) {
  const wait = opts.wait ?? 1500
  let timer: ReturnType<typeof setTimeout> | undefined
  return {
    save(value: unknown) {
      clearTimeout(timer)
      timer = setTimeout(() => {
        const empty = Array.isArray(value) && value.length === 0
        const request =
          empty && opts.removeWhenEmpty ? userData.remove(key) : userData.put(key, value)
        request.catch(() => {})
      }, wait)
    },
    cancel() {
      clearTimeout(timer)
    },
  } satisfies Saver
}
