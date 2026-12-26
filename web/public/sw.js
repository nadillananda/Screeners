// Screeners service worker. It only shows alert notifications sent with Web
// Push, so they arrive even when no Screeners tab is open. It caches nothing
// and never touches page requests.

self.addEventListener('install', () => self.skipWaiting())
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()))

self.addEventListener('push', (event) => {
  let data = {}
  try {
    data = event.data ? event.data.json() : {}
  } catch {
    data = { body: event.data ? event.data.text() : '' }
  }
  event.waitUntil(
    self.registration.showNotification(data.title || 'Screeners', {
      body: data.body || '',
      tag: data.tag || undefined,
      timestamp: data.at || Date.now(),
      icon: '/apple-touch-icon.png',
      data: { url: typeof data.url === 'string' ? data.url : '/' },
    }),
  )
})

self.addEventListener('notificationclick', (event) => {
  event.notification.close()
  const target = new URL(event.notification.data?.url || '/', self.location.origin)
  // Only ever open pages of this site.
  if (target.origin !== self.location.origin) return
  event.waitUntil(openPage(target))
})

async function openPage(target) {
  const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true })
  const open = windows.find((w) => new URL(w.url).origin === target.origin)
  if (open) {
    // The page routes without reloading (see src/lib/push.ts).
    open.postMessage({ type: 'open', url: target.pathname + target.search })
    return open.focus()
  }
  return self.clients.openWindow(target.href)
}

// The browser replaced the subscription (it expired or keys rotated): make a
// new one with the same server key and hand it to the server.
self.addEventListener('pushsubscriptionchange', (event) => {
  event.waitUntil(resubscribe())
})

async function resubscribe() {
  const res = await fetch('/api/v1/push/key', { credentials: 'same-origin' })
  if (!res.ok) return
  const { public_key: key } = await res.json()
  const sub = await self.registration.pushManager.subscribe({
    userVisibleOnly: true,
    applicationServerKey: fromBase64Url(key),
  })
  // The old endpoint stops working; the server drops it after it fails.
  await fetch('/api/v1/me/push', {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(sub.toJSON()),
  })
}

function fromBase64Url(text) {
  const b64 = text.replace(/-/g, '+').replace(/_/g, '/')
  const binary = atob(b64 + '='.repeat((4 - (b64.length % 4)) % 4))
  return Uint8Array.from(binary, (c) => c.charCodeAt(0))
}
