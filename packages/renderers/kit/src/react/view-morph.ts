// The view change of a picture a renderer lays out itself (a canvas, a packing, a lane diagram): the frames between the
// view drawn before and the new one, on the clock the kit's page glide and graph canvas move on.
import {useLayoutEffect, useRef, useState} from 'react'
import {flushSync} from 'react-dom'
import {viewChangeDuration, viewChangeMix} from '../graph-canvas/view-change.js'
import {viewMorphLeastFrames} from '../constants.js'
import {usePainted} from './painted.js'
import type {RendererProps} from './shell/props.js'

/** How a renderer moves its own picture: the frame `mix` (0 to 1) of the way from one view to the next. */
export type ViewMorph<F> = (from: F, to: F, mix: number) => F

/** What `useViewMorph` draws: the frame, whether a change is under way, and how far it is (0 to 1; 1 at rest). */
export interface ViewMorphing<F> {
  /** The frame to draw. */
  frame: F
  /** Whether a change is under way. */
  moving: boolean
  /**
   * How far the change is, on the view change clock (`viewChangeMix`): draw anything else that moves with the view, such
   * as the stage's own offset, from it, so it moves on the same clock. 1 at rest.
   */
  mix: number
}

/** What `useViewMorph` needs besides the frame. */
export interface ViewMorphOptions<F> {
  /** Draws every view at once, as under the host's reduced motion. */
  reducedMotion: boolean
  /**
   * How far the farthest thing drawn travels from `from` to `to`, CSS px, which sets how long the change takes
   * (`viewChangeDuration`); without it, the shortest a view change takes.
   */
  travel?: ((from: F, to: F) => number) | undefined
  /**
   * The document the views are of: a new document is drawn at once rather than moved to, as another comparison is no
   * view change.
   */
  document?: unknown
}

/**
 * The frame to draw of a picture the renderer lays out itself: `frame`, or, after `view` changes (a new scope, a fold
 * opened), a frame `morph` draws between the one drawn last, mid-change included, and `frame`, every frame on the view
 * change clock (`viewChangeMix`), as long as `travel` says the change needs (`viewChangeDuration`). Each step is drawn
 * in its own animation frame, and a slow frame advances the change by at most its `viewMorphLeastFrames`th, so it
 * still moves over several painted frames. A new `document`, a change before the page is first painted (a host's scope
 * replayed just after its first message), and every change under reduced motion, draws `frame` at
 * once; so does a change of `frame` alone (scrubbing, a resize), which moves on to it while a change is under way.
 * `moving` is true while a change is under way, and `mix` says how far it is. Mark the picture's root with the SDK's `ownViewChange`, so the page's
 * own glide leaves what is inside it alone.
 */
export function useViewMorph<F>(frame: F, view: unknown, morph: ViewMorph<F>, options: ViewMorphOptions<F>): ViewMorphing<F> {
  const {reducedMotion, travel, document} = options
  const drawn = useRef(frame)
  const seen = useRef({view, document})
  const latest = useRef({frame, travel})
  const [move, setMove] = useState<{from: F; mix: number; view: unknown}>()
  // A view change before the page is first painted (a host's scope replayed after its first message) was never seen.
  const painted = usePainted()
  useLayoutEffect(() => {
    latest.current = {frame, travel}
  })
  useLayoutEffect(() => {
    const changed = seen.current.view !== view && seen.current.document === document
    seen.current = {view, document}
    if (!changed || reducedMotion || !painted.current) {
      setMove(undefined)
      return undefined
    }
    // From what was drawn last, which may itself be mid-change.
    const from = drawn.current
    const duration = viewChangeDuration(latest.current.travel?.(from, latest.current.frame) ?? 0)
    const most = duration / viewMorphLeastFrames
    let last: number | undefined
    let elapsed = 0
    let handle = 0
    // Set as the next change, or the document or motion setting, replaces this one: its steps stop.
    let stopped = false
    const step = (now: number) => {
      elapsed += last === undefined ? 0 : Math.min(now - last, most)
      last = now
      const done = elapsed >= duration
      // Drawn in this frame, before its layout and paint, so no painted frame misses a step.
      // eslint-disable-next-line @eslint-react/dom-no-flush-sync -- each step must render in its frame, before its paint.
      flushSync(() => setMove(done ? undefined : {from, mix: viewChangeMix(elapsed, duration), view}))
      // This step's own render may have started the next change, which stopped this one: it asks for no more frames,
      // or it would go on drawing its own move between the next change's frames.
      if (!done && !stopped) handle = requestAnimationFrame(step)
    }
    setMove({from, mix: viewChangeMix(0, duration), view})
    handle = requestAnimationFrame(step)
    return () => {
      stopped = true
      cancelAnimationFrame(handle)
    }
  }, [view, document, reducedMotion, painted])
  // Only a move to the view asked for: in the render the view changes, the new frame at rest, so what is measured then
  // (`useKeptView`) is where it goes, not the last change's move. The move to it starts in this commit's effect.
  const current = move?.view === view ? move : undefined
  const shown = current ? morph(current.from, frame, current.mix) : frame
  useLayoutEffect(() => {
    drawn.current = shown
  })
  return {frame: shown, moving: current !== undefined, mix: current?.mix ?? 1}
}

/**
 * `useViewMorph` keyed on the host's scope: a renderer that lays out its own picture moves it from the Changes scope's
 * view to All's and back, rather than drawing the new scope at once. Pass the frame laid out for the scope `props`
 * carries; a renderer whose layout of a new scope arrives later passes the scope it was laid out for to `useViewMorph`
 * instead.
 */
export function useScopeMorph<F>(
  frame: F,
  props: Pick<RendererProps, 'scope' | 'model' | 'reducedMotion'>,
  morph: ViewMorph<F>,
  travel?: (from: F, to: F) => number,
): ViewMorphing<F> {
  return useViewMorph(frame, props.scope ? 'changes' : 'all', morph, {
    reducedMotion: props.reducedMotion,
    travel,
    // The whole document, whichever scope shows: `model` holds only the Changes scope's items for a `subset` renderer.
    document: props.scope?.all ?? props.model,
  })
}
