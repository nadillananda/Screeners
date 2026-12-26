import { describe, expect, it } from 'vitest'
import { fromBase64Url } from './passkeys'
import { pushBlocker, sameKey } from './push'

const env = {
  secure: true,
  serviceWorker: true,
  pushManager: true,
  permission: 'default' as NotificationPermission,
}

describe('pushBlocker', () => {
  it('allows push in a capable, secure browser', () => {
    expect(pushBlocker(env)).toBeNull()
    expect(pushBlocker({ ...env, permission: 'granted' })).toBeNull()
  })

  it('names the reason push cannot work', () => {
    expect(pushBlocker({ ...env, secure: false })).toBe('insecure')
    expect(pushBlocker({ ...env, pushManager: false })).toBe('unsupported')
    expect(pushBlocker({ ...env, permission: null })).toBe('unsupported')
    expect(pushBlocker({ ...env, permission: 'denied' })).toBe('denied')
  })
})

describe('sameKey', () => {
  it('compares a subscription key with the server key', () => {
    const b64 =
      'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4'
    const key = fromBase64Url(b64).buffer
    expect(sameKey(key, b64)).toBe(true)
    expect(sameKey(key, `${b64}=`)).toBe(true)
    expect(sameKey(key, 'BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIg')).toBe(false)
    expect(sameKey(null, b64)).toBe(false)
  })
})
