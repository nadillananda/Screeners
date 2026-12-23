/**
 * One short message at a time at the bottom of the screen. Anything can
 * show one; the app shell renders it.
 */
import { create } from 'zustand'

interface ToastState {
  text: string | null
  /** Bumped on every show so the same text twice restarts the timer. */
  id: number
  show: (text: string) => void
  clear: () => void
}

export const useToast = create<ToastState>()((set) => ({
  text: null,
  id: 0,
  show: (text) => set((s) => ({ text, id: s.id + 1 })),
  clear: () => set({ text: null }),
}))

export const showToast = (text: string) => useToast.getState().show(text)
