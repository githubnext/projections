// The shell's glide across a change of scope: the page measured as the host's new scope arrives, then moved, once the
// renderer draws it, from where each block was to where it is (`captureGlide`, `playGlide`).
import {createContext, use, useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, type RefObject} from 'react'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import {captureGlide, playGlide, stopGlide, type GlideCapture} from '../scope-glide.js'
import {usePainted} from '../painted.js'

/** Takes whether a part of the picture is still drawing the new scope (`useScopeLanding`). */
export type ScopeLandingReporter = (part: string, pending: boolean) => void

/** The shell's reporter of parts still drawing a new scope; absent outside a kit renderer. */
export const ScopeLandingContext = createContext<ScopeLandingReporter | undefined>(undefined)

/**
 * Glides the page under `root` from the view the old scope drew to the one the new scope draws, whenever the host
 * switches between Changes and All (`scope` given or not): it measures the page as the host's filter arrives, before the renderer
 * draws anything of the new scope, and starts the glide before the new scope is first painted, once no part of
 * the picture is still drawing it (`useScopeLanding`). Under reduced motion (`environment`, the host's) the new scope lands at once.
 */
export function useScopeGlide(
  root: RefObject<HTMLElement | null>,
  client: RendererClient | undefined,
  scope: unknown,
  environment: {reducedMotion: boolean} | undefined,
): ScopeLandingReporter {
  const scoped = scope !== undefined
  const reducedMotion = environment?.reducedMotion === true
  const shown = useRef(scoped)
  const motion = useRef(!reducedMotion)
  // The page as the old scope drew it, from the filter's arrival until the new scope is drawn, then until it lands.
  const captured = useRef<GlideCapture>(undefined)
  const waiting = useRef<GlideCapture>(undefined)
  const pending = useRef(new Set<string>())
  // A scope that arrives before the page is first painted (replayed after the host's first message) lands at once.
  const painted = usePainted()
  useLayoutEffect(() => {
    motion.current = !reducedMotion
    if (!reducedMotion) return
    // Reduced motion from now: what was measured lands at once, and a glide under way stops where the view puts it.
    captured.current = undefined
    waiting.current = undefined
    if (root.current) stopGlide(root.current)
  }, [reducedMotion, root])
  useEffect(
    () =>
      client?.subscribe(message => {
        if (message.type !== 'filter' || message.changesOnly === shown.current || !motion.current || !painted.current || !root.current) {
          return
        }
        captured.current = captureGlide(root.current)
      }),
    [client, root, painted],
  )
  const play = useCallback(() => {
    const capture = waiting.current
    if (!capture || pending.current.size || !root.current) return
    waiting.current = undefined
    if (!motion.current) return
    // Now, in the commit that draws the new scope, before it is painted: a frame later, one frame would show the new
    // view at rest before the glide drew it back where it was.
    playGlide(root.current, capture)
  }, [root])
  useLayoutEffect(() => {
    if (shown.current === scoped) return
    shown.current = scoped
    waiting.current = captured.current
    captured.current = undefined
    play()
  }, [scoped, play])
  return useMemo<ScopeLandingReporter>(
    () => (part, busy) => {
      if (busy) {
        pending.current.add(part)
        return
      }
      // Once every part this commit draws has said whether it is still drawing (layout effects, children first, run
      // before the microtask), and still before the paint: one part done while a sibling starts waits for it.
      if (pending.current.delete(part)) queueMicrotask(play)
    },
    [play],
  )
}

/**
 * Tells the shell this part of the picture is still drawing the scope the host switched to (`pending`), as while its
 * layout of the new scope is computed in the background: the page's glide to the new scope waits until it has drawn it,
 * so the glide starts from the old view and ends on the new one rather than on the old one drawn again. A renderer
 * whose new scope is drawn in the render the switch makes needs none.
 */
export function useScopeLanding(pending: boolean): void {
  const report = use(ScopeLandingContext)
  const part = useId()
  useLayoutEffect(() => {
    report?.(part, pending)
  }, [report, part, pending])
  useLayoutEffect(() => () => report?.(part, false), [report, part])
}
