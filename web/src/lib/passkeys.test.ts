import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  assertionJSON,
  creationOptions,
  deviceLabel,
  fromBase64Url,
  passkeyBlocker,
  registrationJSON,
  requestOptions,
  toBase64Url,
} from './passkeys'

const bytes = (...b: number[]) => new Uint8Array(b)

describe('base64url', () => {
  it('round trips without padding or unsafe characters', () => {
    const data = bytes(251, 255, 191, 0, 1, 2, 3)
    const text = toBase64Url(data)
    expect(text).not.toMatch(/[+/=]/)
    expect([...fromBase64Url(text)]).toEqual([...data])
  })

  it('reads every padding length', () => {
    for (const n of [0, 1, 2, 3, 4, 5]) {
      const data = new Uint8Array(n).map((_, i) => i * 37)
      expect([...fromBase64Url(toBase64Url(data))]).toEqual([...data])
    }
  })
})

describe('options from the server', () => {
  it('decodes the challenge, user id and excluded credentials', () => {
    const opts = creationOptions({
      publicKey: {
        challenge: toBase64Url(bytes(1, 2, 3)),
        user: { id: toBase64Url(bytes(9, 9)), name: 'ada', displayName: 'Ada' },
        excludeCredentials: [{ type: 'public-key', id: toBase64Url(bytes(7)) }],
        rp: { id: 'localhost', name: 'Screeners' },
        timeout: 60000,
      },
    })
    expect([...new Uint8Array(opts.challenge as ArrayBuffer)]).toEqual([1, 2, 3])
    expect([...new Uint8Array(opts.user.id as ArrayBuffer)]).toEqual([9, 9])
    expect(opts.user.displayName).toBe('Ada')
    expect([...new Uint8Array(opts.excludeCredentials?.[0]?.id as ArrayBuffer)]).toEqual([7])
    expect(opts.rp.id).toBe('localhost')
    expect(opts.timeout).toBe(60000)
  })

  it('leaves out allowCredentials when the server sends none', () => {
    const opts = requestOptions({ publicKey: { challenge: toBase64Url(bytes(5)) } })
    expect('allowCredentials' in opts).toBe(false)
    expect([...new Uint8Array(opts.challenge as ArrayBuffer)]).toEqual([5])
  })
})

describe('credentials to the server', () => {
  const buf = (...b: number[]) => bytes(...b).buffer

  it('encodes a new passkey', () => {
    const cred = {
      id: 'abc',
      rawId: buf(1),
      type: 'public-key',
      response: {
        attestationObject: buf(2),
        clientDataJSON: buf(3),
        getTransports: () => ['internal'],
      },
      getClientExtensionResults: () => ({ credProps: { rk: true } }),
    } as unknown as PublicKeyCredential
    expect(registrationJSON(cred)).toEqual({
      id: 'abc',
      rawId: 'AQ',
      type: 'public-key',
      response: { attestationObject: 'Ag', clientDataJSON: 'Aw', transports: ['internal'] },
      extensions: { credProps: { rk: true } },
    })
  })

  it('encodes a sign-in, including a missing user handle', () => {
    const cred = {
      id: 'abc',
      rawId: buf(1),
      type: 'public-key',
      response: {
        authenticatorData: buf(4),
        clientDataJSON: buf(5),
        signature: buf(6),
        userHandle: null,
      },
      getClientExtensionResults: () => ({}),
    } as unknown as PublicKeyCredential
    const json = assertionJSON(cred)
    expect(json.response).toEqual({
      authenticatorData: 'BA',
      clientDataJSON: 'BQ',
      signature: 'Bg',
      userHandle: null,
    })
  })
})

describe('device labels', () => {
  it('names common browsers and systems', () => {
    expect(
      deviceLabel(
        'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36',
      ),
    ).toBe('Chrome on Mac')
    expect(
      deviceLabel(
        'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1',
      ),
    ).toBe('Safari on iPhone or iPad')
    expect(
      deviceLabel('Mozilla/5.0 (Windows NT 10.0; rv:140.0) Gecko/20100101 Firefox/140.0'),
    ).toBe('Firefox on Windows')
    expect(deviceLabel('curl/8')).toBe('Passkey on this device')
  })
})

describe('when passkeys cannot work', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('names an insecure page before blaming the browser', () => {
    vi.stubGlobal('window', { isSecureContext: false })
    expect(passkeyBlocker()).toMatch(/secure page/)
    vi.stubGlobal('window', { isSecureContext: true })
    expect(passkeyBlocker()).toMatch(/cannot use passkeys/)
  })
})
