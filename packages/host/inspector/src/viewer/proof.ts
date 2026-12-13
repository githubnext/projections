// A viewer page that lost its server checks that the server now at its URL holds its token before it sends the token
// there: another process may have taken the port after the viewer stopped. The server proves it with HMAC-SHA256 of a
// fresh nonce keyed by the token (`projections view`'s `GET /proof`), which the page checks with the token it has.

/** What the proof signs before the nonce, as the viewer signs it, so a proof is good for nothing else. */
export const proofContext = 'projections-viewer-proof\n'

/** How many random bytes a nonce has: 128 bits, so a proof can't be fetched ahead for it. */
export const proofNonceBytes = 16

/** Bytes as lowercase hex. */
const hex = (bytes: Uint8Array) => [...bytes].map(byte => byte.toString(16).padStart(2, '0')).join('')

/** The proof a server holding `token` gives for `nonce`: HMAC-SHA256 keyed by the token over the context and the nonce. */
export async function proofOf(token: string, nonce: string): Promise<string> {
  const encoder = new TextEncoder()
  const key = await crypto.subtle.importKey('raw', encoder.encode(token), {name: 'HMAC', hash: 'SHA-256'}, false, ['sign'])
  return hex(new Uint8Array(await crypto.subtle.sign('HMAC', key, encoder.encode(`${proofContext}${nonce}`))))
}

/**
 * Whether the server at `base`'s origin proves it holds the token in `base`'s path (its first segment), asked without
 * the token or a referrer. False for any answer but the right proof, and when it can't be asked.
 */
export async function serverProves(base: URL, signal?: AbortSignal, request: typeof fetch = fetch): Promise<boolean> {
  const token = base.pathname.split('/').find(part => part !== '')
  if (token === undefined) return false
  const nonce = hex(crypto.getRandomValues(new Uint8Array(proofNonceBytes)))
  try {
    const response = await request(new URL(`/proof?nonce=${nonce}`, base.origin), {
      ...(signal ? {signal} : {}),
      cache: 'no-store',
      credentials: 'omit',
      referrerPolicy: 'no-referrer',
    })
    if (!response.ok) return false
    return (await response.text()).trim() === (await proofOf(token, nonce))
  } catch {
    return false
  }
}
