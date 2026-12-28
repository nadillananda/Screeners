import { type RefObject, useEffect, useLayoutEffect, useState } from 'react'
import type { Screen } from '../../lib/protocol/Screen'
import { useScreenerStore } from '../screener/store'

/** Points the stream at `screen` while the page is open, and back after. */
export function usePageScreen(screen: Screen): void {
  const setPageScreen = useScreenerStore((s) => s.setPageScreen)
  useEffect(() => setPageScreen(screen), [screen, setPageScreen])
  useEffect(() => () => setPageScreen(null), [setPageScreen])
}

/** Size of an element, kept up to date. */
export function useSize(ref: RefObject<HTMLElement | null>): { w: number; h: number } {
  const [size, setSize] = useState({ w: 0, h: 0 })
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    setSize({ w: el.clientWidth, h: el.clientHeight })
    const ro = new ResizeObserver(([entry]) => {
      if (entry) setSize({ w: entry.contentRect.width, h: entry.contentRect.height })
    })
    ro.observe(el)
    return () => ro.disconnect()
  }, [ref])
  return size
}
