/**
 * Passkey ceremonies in the browser. The server sends WebAuthn options with
 * binary fields as unpadded base64url and expects the same encoding back.
 * Conversion is done by hand so it works in browsers without the newer
 * `parseCreationOptionsFromJSON` and `toJSON` helpers.
 */

interface DescriptorJSON {
  type: string
  id: string
  transports?: string[]
}

export interface CreationOptionsJSON {
  publicKey: {
    challenge: string
    user: { id: string; name: string; displayName: string }
    excludeCredentials?: DescriptorJSON[]
    [key: string]: unknown
  }
}

export interface RequestOptionsJSON {
  publicKey: {
    challenge: string
    allowCredentials?: DescriptorJSON[]
    [key: string]: unknown
  }
  mediation?: string
}

export function toBase64Url(data: ArrayBuffer | Uint8Array): string {
  const bytes = data instanceof Uint8Array ? data : new Uint8Array(data)
  let binary = ''
  for (const b of bytes) binary += String.fromCharCode(b)
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

export function fromBase64Url(text: string): Uint8Array<ArrayBuffer> {
  const b64 = text.replace(/-/g, '+').replace(/_/g, '/')
  const binary = atob(b64 + '='.repeat((4 - (b64.length % 4)) % 4))
  const out = new Uint8Array(binary.length)
  for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i)
  return out
}

function descriptor(d: DescriptorJSON): PublicKeyCredentialDescriptor {
  return {
    type: d.type as PublicKeyCredentialType,
    id: fromBase64Url(d.id),
    ...(d.transports ? { transports: d.transports as AuthenticatorTransport[] } : {}),
  }
}

export function creationOptions(json: CreationOptionsJSON): PublicKeyCredentialCreationOptions {
  const pk = json.publicKey
  const { excludeCredentials, ...rest } = pk
  return {
    ...(rest as unknown as PublicKeyCredentialCreationOptions),
    challenge: fromBase64Url(pk.challenge),
    user: { ...pk.user, id: fromBase64Url(pk.user.id) },
    ...(excludeCredentials ? { excludeCredentials: excludeCredentials.map(descriptor) } : {}),
  }
}

export function requestOptions(json: RequestOptionsJSON): PublicKeyCredentialRequestOptions {
  const pk = json.publicKey
  const { allowCredentials, ...rest } = pk
  return {
    ...(rest as unknown as PublicKeyCredentialRequestOptions),
    challenge: fromBase64Url(pk.challenge),
    ...(allowCredentials ? { allowCredentials: allowCredentials.map(descriptor) } : {}),
  }
}

export function registrationJSON(cred: PublicKeyCredential) {
  const r = cred.response as AuthenticatorAttestationResponse
  return {
    id: cred.id,
    rawId: toBase64Url(cred.rawId),
    type: cred.type,
    response: {
      attestationObject: toBase64Url(r.attestationObject),
      clientDataJSON: toBase64Url(r.clientDataJSON),
      ...(typeof r.getTransports === 'function' ? { transports: r.getTransports() } : {}),
    },
    extensions: cred.getClientExtensionResults(),
  }
}

export function assertionJSON(cred: PublicKeyCredential) {
  const r = cred.response as AuthenticatorAssertionResponse
  return {
    id: cred.id,
    rawId: toBase64Url(cred.rawId),
    type: cred.type,
    response: {
      authenticatorData: toBase64Url(r.authenticatorData),
      clientDataJSON: toBase64Url(r.clientDataJSON),
      signature: toBase64Url(r.signature),
      userHandle: r.userHandle ? toBase64Url(r.userHandle) : null,
    },
    extensions: cred.getClientExtensionResults(),
  }
}

/**
 * Why passkeys cannot work on this page, or `null` when they can. Browsers
 * hide the WebAuthn API on plain http pages other than localhost, which
 * self-hosters on a LAN address run into first.
 */
export function passkeyBlocker(): string | null {
  if (typeof window === 'undefined') return 'Passkeys need a browser.'
  if (!window.isSecureContext) {
    return 'Passkeys only work on a secure page. Open this site over https, or on localhost while developing.'
  }
  if (
    typeof window.PublicKeyCredential !== 'function' ||
    typeof navigator.credentials?.create !== 'function'
  ) {
    return 'This browser cannot use passkeys. A recent Chrome, Edge, Safari or Firefox can, and so can most phones.'
  }
  return null
}

function isPublicKey(c: Credential | null): c is PublicKeyCredential {
  return c != null && c.type === 'public-key'
}

/** Asks the browser to make a passkey. Resolves to what the server expects. */
export async function createPasskey(json: CreationOptionsJSON) {
  const cred = await navigator.credentials.create({ publicKey: creationOptions(json) })
  if (!isPublicKey(cred)) throw new Error('No passkey was created.')
  return registrationJSON(cred)
}

/**
 * Asks the browser for any passkey saved for this site. The server's
 * `mediation` hint is for autofill sign-in, which this button flow is not.
 */
export async function getPasskey(json: RequestOptionsJSON) {
  const cred = await navigator.credentials.get({ publicKey: requestOptions(json) })
  if (!isPublicKey(cred)) throw new Error('No passkey was picked.')
  return assertionJSON(cred)
}

/** A short, human message for a failed ceremony. */
export function passkeyErrorMessage(err: unknown): string {
  const name = err instanceof DOMException || err instanceof Error ? err.name : ''
  switch (name) {
    case 'NotAllowedError':
    case 'AbortError':
      return 'The passkey prompt was closed or timed out. Try again when you are ready.'
    case 'InvalidStateError':
      return 'This device already holds a passkey for this account.'
    case 'SecurityError':
      return "This page's address does not match the one the server expects (PUBLIC_URL), or the page is not on https."
    case 'NotSupportedError':
      return 'This device cannot make a passkey. Try your phone or a security key.'
  }
  return err instanceof Error ? err.message : 'Something went wrong with the passkey.'
}

/** A label for a new passkey, like "Chrome on Mac". */
export function deviceLabel(ua: string = navigator.userAgent): string {
  const os = /iPhone|iPad/.test(ua)
    ? 'iPhone or iPad'
    : /Android/.test(ua)
      ? 'Android'
      : /Mac OS X|Macintosh/.test(ua)
        ? 'Mac'
        : /Windows/.test(ua)
          ? 'Windows'
          : /CrOS/.test(ua)
            ? 'ChromeOS'
            : /Linux/.test(ua)
              ? 'Linux'
              : 'this device'
  const browser = /Edg\//.test(ua)
    ? 'Edge'
    : /Firefox\//.test(ua)
      ? 'Firefox'
      : /Chrome\//.test(ua)
        ? 'Chrome'
        : /Safari\//.test(ua)
          ? 'Safari'
          : null
  return browser ? `${browser} on ${os}` : `Passkey on ${os}`
}
