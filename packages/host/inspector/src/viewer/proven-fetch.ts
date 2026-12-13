// A served viewer page's requests to its own server, each sent only once the server proves it holds the page's token
// (`serverProves`): the renderer catalog, renderer documents, renderer frames' own loads and whatever else the page
// loads from the token's URLs, not only the viewer's own API. Another process may have taken the port since the page
// last heard from the viewer.
import {setRendererLoadCheck} from '@githubnext/projections-host'
import {serverProves} from './proof.js'

/** Why a request to the viewer's origin wasn't sent. */
export const unprovenMessage = "The server at the viewer's address doesn't prove it is the viewer"

/** The URL a `fetch` call asks for, against the page. */
function requested(input: RequestInfo | URL, view: Pick<Window, 'location'>): URL {
  if (input instanceof URL) return input
  return new URL(typeof input === 'string' ? input : input.url, view.location.href)
}

/**
 * Guards the page's loads from `base`'s origin (`guardPageFetch`), and its renderer frames' too: a frame loads a
 * renderer's URL there only once the server proves it holds the token. Returns a function that stops.
 */
export function guardPage(base: URL, native: typeof fetch): () => void {
  const restore = guardPageFetch(base, native)
  setRendererLoadCheck(async url => url.origin !== base.origin || serverProves(base, undefined, native))
  return () => {
    setRendererLoadCheck(undefined)
    restore()
  }
}

/**
 * Makes the page's `fetch` send a request to `base`'s origin only once the server there proves it holds the token
 * `base` carries; requests elsewhere go as they are. The proof itself is asked with `native`, the page's own `fetch`.
 * Returns a function that restores it.
 */
export function guardPageFetch(base: URL, native: typeof fetch, view: Pick<Window, 'fetch' | 'location'> = globalThis): () => void {
  const guarded: typeof fetch = async (input, init) => {
    if (requested(input, view).origin === base.origin) {
      const signal = init?.signal ?? (input instanceof Request ? input.signal : undefined)
      if (!(await serverProves(base, signal ?? undefined, native))) throw new TypeError(unprovenMessage)
    }
    return native(input, init)
  }
  view.fetch = guarded
  return () => {
    if (view.fetch === guarded) view.fetch = native
  }
}
