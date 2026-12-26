/**
 * Web Push on this browser: a service worker (`public/sw.js`) and a push
 * subscription the server sends alert notifications to, even when no tab
 * is open. A subscription belongs to the sign-in session it was made in,
 * so signing out stops it on the server; signing back in as the same
 * person turns it on again.
 */
import { pushApi } from './api'
import { deviceLabel, fromBase64Url, toBase64Url } from './passkeys'
import { load, remove, save } from './storage'

/** Who turned push on in this browser, so sign-in only resumes it for them. */
const OWNER_KEY = 'screeners.push.owner'

export type PushBlocker = 'insecure' | 'unsupported' | 'denied' | null

/** Why push cannot be turned on here, or `null` when it can. */
export function pushBlocker(env: {
  secure: boolean
  serviceWorker: boolean
  pushManager: boolean
  permission: NotificationPermission | null
}): PushBlocker {
  if (!env.secure) return 'insecure'
  if (!env.serviceWorker || !env.pushManager || env.permission == null) return 'unsupported'
  return env.permission === 'denied' ? 'denied' : null
}

export function currentBlocker(): PushBlocker {
  return pushBlocker({
    secure: globalThis.isSecureContext === true,
    serviceWorker: typeof navigator !== 'undefined' && 'serviceWorker' in navigator,
    pushManager: typeof window !== 'undefined' && 'PushManager' in window,
    permission: typeof Notification === 'undefined' ? null : Notification.permission,
  })
}

/** True when `key` (from the subscription) is the server key `b64`. */
export function sameKey(key: ArrayBuffer | null | undefined, b64: string): boolean {
  return key != null && toBase64Url(key) === b64.replace(/=+$/, '')
}

let registration: Promise<ServiceWorkerRegistration> | null = null

/** Registers the service worker once and waits until it is active. */
export function serviceWorker(): Promise<ServiceWorkerRegistration> {
  registration ??= navigator.serviceWorker
    .register('/sw.js', { scope: '/' })
    .then(() => navigator.serviceWorker.ready)
  return registration
}

export async function localSubscription(): Promise<PushSubscription | null> {
  if (currentBlocker() === 'unsupported' || currentBlocker() === 'insecure') return null
  const reg = await navigator.serviceWorker.getRegistration('/')
  return (await reg?.pushManager.getSubscription()) ?? null
}

/** Asks for permission, subscribes this browser and registers it. */
export async function enablePush(userId: string): Promise<void> {
  const permission = await Notification.requestPermission()
  if (permission !== 'granted') {
    throw new Error(
      permission === 'denied'
        ? 'Notifications are blocked for this site in the browser settings.'
        : 'Notifications were not allowed.',
    )
  }
  const { public_key: key } = await pushApi.key()
  const reg = await serviceWorker()
  let sub = await reg.pushManager.getSubscription()
  // A subscription made for another server key cannot be reused.
  if (sub && !sameKey(sub.options.applicationServerKey, key)) {
    await sub.unsubscribe()
    sub = null
  }
  sub ??= await reg.pushManager.subscribe({
    userVisibleOnly: true,
    applicationServerKey: fromBase64Url(key),
  })
  await pushApi.add({ ...sub.toJSON(), label: deviceLabel() })
  save(OWNER_KEY, userId)
}

/** Turns push off here: tells the server, then drops the subscription. */
export async function disablePush(): Promise<void> {
  const sub = await localSubscription()
  remove(OWNER_KEY)
  if (!sub) return
  try {
    await pushApi.removeEndpoint(sub.endpoint)
  } catch {
    // Signed out or offline: the server forgets it with the session.
  }
  await sub.unsubscribe()
}

/**
 * After sign-in: if this person turned push on here before, register the
 * browser again under the new session. Someone else signing in on the same
 * browser does not get push until they turn it on themselves.
 */
export async function resumePush(userId: string): Promise<boolean> {
  if (currentBlocker() !== null || Notification.permission !== 'granted') return false
  if (load<string | null>(OWNER_KEY, null) !== userId) return false
  const sub = await localSubscription()
  if (!sub) return false
  try {
    const { public_key: key } = await pushApi.key()
    if (!sameKey(sub.options.applicationServerKey, key)) return false
    await pushApi.add({ ...sub.toJSON(), label: deviceLabel() })
    return true
  } catch {
    return false
  }
}

/** Whether this browser currently gets push for `userId`. */
export async function pushOnHere(userId: string): Promise<boolean> {
  if (load<string | null>(OWNER_KEY, null) !== userId) return false
  return (await localSubscription()) != null
}

/** Notification clicks ask an open tab to show a page (see `sw.js`). */
export function onOpenRequest(open: (path: string) => void): () => void {
  if (typeof navigator === 'undefined' || !('serviceWorker' in navigator)) return () => {}
  const handler = (event: MessageEvent<{ type?: string; url?: string }>) => {
    const url = event.data?.url
    if (event.data?.type === 'open' && typeof url === 'string' && url.startsWith('/')) open(url)
  }
  navigator.serviceWorker.addEventListener('message', handler)
  return () => navigator.serviceWorker.removeEventListener('message', handler)
}
