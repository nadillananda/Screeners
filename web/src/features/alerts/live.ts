/**
 * Turns alert events from the stream into something the user notices: the
 * list in the bell, a toast, and a desktop notification when the tab is in
 * the background and the user turned those on.
 */

import type { AlertEventInfo } from '../../lib/api'
import { navigate } from '../../lib/router'
import { stream } from '../../lib/stream'
import { showToast } from '../../lib/toast'
import { useAccountStore } from '../account/store'
import { describeEvent, useAlertsStore } from './store'

export function desktopSupported(): boolean {
  return typeof Notification !== 'undefined'
}

function notifyDesktop(e: AlertEventInfo): void {
  if (!useAlertsStore.getState().desktop || !desktopSupported()) return
  if (Notification.permission !== 'granted' || document.visibilityState === 'visible') return
  try {
    const n = new Notification(describeEvent(e), {
      body: 'Screeners alert. Click to open the chart.',
      tag: `${e.alert_id}:${e.pair_id}`,
      icon: '/favicon.svg',
    })
    n.onclick = () => {
      window.focus()
      navigate({ chart: e.pair_id })
      n.close()
    }
  } catch {
    // Some browsers only allow notifications from a service worker.
  }
}

let started = false

export function startAlertFeed(): void {
  if (started) return
  started = true
  stream.on('alert', ({ alert }) => {
    const info = useAlertsStore.getState().receive(alert)
    showToast(describeEvent(info))
    notifyDesktop(info)
  })
  // Load history on sign-in, clear it on sign-out.
  const follow = (signedIn: boolean) => {
    const alerts = useAlertsStore.getState()
    alerts.reset()
    if (signedIn) alerts.load().catch(() => {})
  }
  follow(useAccountStore.getState().status === 'signedIn')
  useAccountStore.subscribe((s, prev) => {
    if (s.status !== prev.status || s.me?.id !== prev.me?.id) follow(s.status === 'signedIn')
  })
}
