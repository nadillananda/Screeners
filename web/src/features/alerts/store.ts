/**
 * The signed-in user's alerts and what they fired. Live events come over
 * the WebSocket (see `live.ts`); history loads from the API.
 */
import { create } from 'zustand'
import { type AlertEventInfo, type AlertInfo, alertsApi } from '../../lib/api'
import { pairLabel } from '../../lib/format'
import type { AlertEvent } from '../../lib/protocol/AlertEvent'
import type { Screen } from '../../lib/protocol/Screen'
import { load, save } from '../../lib/storage'

const SEEN_KEY = 'screeners.alerts.seenAt'
const NOTIFY_KEY = 'screeners.alerts.desktop'
const MAX_EVENTS = 100

interface AlertsState {
  alerts: AlertInfo[]
  events: AlertEventInfo[]
  loaded: boolean
  /** Events since the panel was last opened. */
  unread: number
  panelOpen: boolean
  /** Desktop notifications while the tab is in the background. */
  desktop: boolean
  /** Web Push on this browser: unknown until checked, then on or off. */
  push: 'unknown' | 'on' | 'off'

  load: () => Promise<void>
  create: (input: {
    name: string
    screen: Screen
    onEnter: boolean
    onLeave: boolean
    push?: boolean
    once?: boolean
    endsAt?: string | null
  }) => Promise<AlertInfo>
  update: (id: string, patch: Parameters<typeof alertsApi.update>[1]) => Promise<void>
  remove: (id: string) => Promise<void>
  receive: (event: AlertEvent) => AlertEventInfo
  openPanel: () => void
  closePanel: () => void
  setDesktop: (on: boolean) => void
  setPush: (push: AlertsState['push']) => void
  reset: () => void
}

export function fromLive(e: AlertEvent): AlertEventInfo {
  return {
    id: `live:${e.alert_id}:${e.pair_id}:${e.at}`,
    alert_id: e.alert_id,
    screen_name: e.screen_name,
    pair_id: e.pair_id,
    kind: e.kind,
    price: e.price,
    created_at: new Date(e.at).toISOString(),
  }
}

/** "SOL/USDT entered “Oversold”". */
export function describeEvent(e: Pick<AlertEventInfo, 'pair_id' | 'kind' | 'screen_name'>): string {
  const verb = e.kind === 'enter' ? 'entered' : 'left'
  return `${pairLabel(e.pair_id)} ${verb} “${e.screen_name}”`
}

export function countUnread(events: readonly AlertEventInfo[], seenAt: number): number {
  return events.filter((e) => Date.parse(e.created_at) > seenAt).length
}

export const useAlertsStore = create<AlertsState>()((set, get) => ({
  alerts: [],
  events: [],
  loaded: false,
  unread: 0,
  panelOpen: false,
  desktop: load<boolean>(NOTIFY_KEY, false),
  push: 'unknown',

  load: async () => {
    const [alerts, events] = await Promise.all([alertsApi.list(), alertsApi.events(MAX_EVENTS)])
    const unread = get().panelOpen ? 0 : countUnread(events, load<number>(SEEN_KEY, 0))
    set({ alerts, events, loaded: true, unread })
  },
  create: async ({ name, screen, onEnter, onLeave, push = true, once = false, endsAt = null }) => {
    const alert = await alertsApi.create({
      name,
      screen,
      on_enter: onEnter,
      on_leave: onLeave,
      push,
      once,
      ends_at: endsAt,
    })
    set((s) => ({ alerts: [...s.alerts, alert] }))
    return alert
  },
  update: async (id, patch) => {
    const next = await alertsApi.update(id, patch)
    set((s) => ({ alerts: s.alerts.map((a) => (a.id === id ? next : a)) }))
  },
  remove: async (id) => {
    await alertsApi.remove(id)
    set((s) => ({ alerts: s.alerts.filter((a) => a.id !== id) }))
  },
  receive: (event) => {
    const info = fromLive(event)
    set((s) => ({
      events: [info, ...s.events].slice(0, MAX_EVENTS),
      unread: s.panelOpen ? 0 : s.unread + 1,
    }))
    if (get().panelOpen) save(SEEN_KEY, Date.now())
    return info
  },
  openPanel: () => {
    save(SEEN_KEY, Date.now())
    set({ panelOpen: true, unread: 0 })
  },
  closePanel: () => set({ panelOpen: false }),
  setDesktop: (desktop) => {
    save(NOTIFY_KEY, desktop)
    set({ desktop })
  },
  setPush: (push) => set({ push }),
  reset: () => set({ alerts: [], events: [], loaded: false, unread: 0, panelOpen: false }),
}))
