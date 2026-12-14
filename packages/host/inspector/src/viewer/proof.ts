// A viewer page sends its token only to a server that proves it holds it: another process may have taken the port
// since the page last heard from the viewer (it stopped, or the page was suspended). The server proves it with
// HMAC-SHA256 of a fresh challenge keyed by the token (`projections view`'s `GET /proof`), which the page checks with
// the token it has, before every request that carries the token.
import {hmacSha256} from './sha256.js'
import {challengeBytes, hexRadix} from './constants/proof.js'

/** What the proof signs before the challenge, as the viewer signs it, so a proof is good for nothing else. */
export const proofContext = 'projections-viewer-proof\n'

/** Bytes as lowercase hex. */
const hex = (bytes: Uint8Array) => [...bytes].map(byte => byte.toString(hexRadix).padStart(2, '0')).join('')

/** The proof a server holding `token` gives for `challenge`: HMAC-SHA256 keyed by the token over the context and it. */
export function proofOf(token: string, challenge: string): string {
  const encoder = new TextEncoder()
  return hex(hmacSha256(encoder.encode(token), encoder.encode(`${proofContext}${challenge}`)))
}

/**
 * Whether the server at `base`'s origin proves it holds the token in `base`'s path (its first segment), asked without
 * the token or a referrer. False for any answer but the right proof, and when it can't be asked.
 */
export async function serverProves(base: URL, signal?: AbortSignal, request: typeof fetch = fetch): Promise<boolean> {
  const token = base.pathname.split('/').find(part => part !== '')
  if (token === undefined) return false
  const challenge = hex(crypto.getRandomValues(new Uint8Array(challengeBytes)))
  try {
    const response = await request(new URL(`/proof?challenge=${challenge}`, base.origin), {
      ...(signal ? {signal} : {}),
      cache: 'no-store',
      credentials: 'omit',
      referrerPolicy: 'no-referrer',
    })
    if (!response.ok) return false
    return (await response.text()).trim() === proofOf(token, challenge)
  } catch {
    return false
  }
}
