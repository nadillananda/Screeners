/**
 * Turns alert events from the stream into something the user notices: the
 * list in the bell, a toast, and a desktop notification when the tab is in
 * the background and the user turned those on. With Web Push on, the
 * service worker shows that notification instead, so it is not doubled.
 */

import type { AlertEventInfo } from '../../lib/api'
import { onOpenRequest, pushOnHere, resumePush } from '../../lib/push'
import { navigate, openPath } from '../../lib/router'
import { stream } from '../../lib/stream'
import { showToast } from '../../lib/toast'
import { useAccountStore } from '../account/store'
import { describeEvent, useAlertsStore } from './store'

export function desktopSupported(): boolean {
  return typeof Notification !== 'undefined'
}

function notifyDesktop(e: AlertEventInfo): void {
  const { desktop, push } = useAlertsStore.getState()
  if (!desktop || push === 'on' || !desktopSupported()) return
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
  // A click on a push notification asks this tab to show the page.
  onOpenRequest(openPath)
  // Load history on sign-in, clear it on sign-out, and pick push back up
  // for the person who turned it on in this browser.
  const follow = (userId: string | null) => {
    const alerts = useAlertsStore.getState()
    alerts.reset()
    alerts.setPush('unknown')
    if (!userId) return
    alerts.load().catch(() => {})
    void resumePush(userId)
      .then(async (resumed) => resumed || (await pushOnHere(userId)))
      .then((on) => alerts.setPush(on ? 'on' : 'off'))
      .catch(() => alerts.setPush('off'))
  }
  const userOf = (s: ReturnType<typeof useAccountStore.getState>) =>
    s.status === 'signedIn' ? (s.me?.id ?? null) : null
  follow(userOf(useAccountStore.getState()))
  useAccountStore.subscribe((s, prev) => {
    if (s.status !== prev.status || s.me?.id !== prev.me?.id) follow(userOf(s))
  })
}
