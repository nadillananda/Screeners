import { describe, expect, it } from 'vitest'
import caddy from '../../../../infra/caddy/Caddyfile?raw'
import bundle from '../../../node_modules/lightweight-charts/dist/lightweight-charts.production.mjs?raw'

async function sha256(text: string): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))
  return btoa(String.fromCharCode(...new Uint8Array(digest)))
}

// The chart library adds an inline <style> for its "Charting by TradingView"
// logo. Our CSP allows exactly that style by hash, so an upgrade that changes
// the style must update the hash in the Caddyfile too.
describe('TradingView credit', () => {
  it('the CSP allows the logo style of the installed chart library', async () => {
    const style = /"(a#tv-attr-logo\{[^"]*)"/.exec(bundle)?.[1]
    expect(style, 'logo style not found in the library bundle').toBeTruthy()
    expect(caddy).toContain(`'sha256-${await sha256(style ?? '')}'`)
  })
})
