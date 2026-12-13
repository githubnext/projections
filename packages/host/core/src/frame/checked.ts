import type {RendererLoadCheck} from './documents.js'
import type {FrameLifecycle} from './lifecycle.js'

/**
 * The URL a new frame starts loading: the renderer's, unless its page opens the document itself (`opened`) or checks
 * the URL first (`check`), when the frame starts empty.
 */
export function startUrl(url: URL, opened: boolean, check: RendererLoadCheck | undefined): URL | undefined {
  return opened || check ? undefined : url
}

/**
 * Loads the renderer's `url` into `iframe` once the page's check (`setRendererLoadCheck`) allows it; fails the frame
 * when the check refuses it. A check that settles after the frame stopped, or after it started opening its document
 * another way (its fallback, `FrameLifecycle.reopening`), changes nothing. Nothing for a frame whose page opens the
 * document itself (`opened`), or a page with no check (the frame started with the URL, `startUrl`).
 */
export function loadChecked(
  iframe: HTMLIFrameElement,
  url: URL,
  lifecycle: FrameLifecycle,
  check: RendererLoadCheck | undefined,
  opened: boolean,
): void {
  if (opened || !check) return
  const current = () => lifecycle.status === 'loading' && !lifecycle.reopening
  const refused = (reason: string) => lifecycle.fail(`The renderer's address was not loaded: ${reason}`)
  check(url).then(
    allowed => {
      if (!current()) return
      if (allowed) iframe.src = url.href
      else refused('the page refused it')
    },
    (error: unknown) => {
      if (current()) refused(error instanceof Error ? error.message : String(error))
    },
  )
}
