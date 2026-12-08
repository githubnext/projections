// The size a renderer's frame was last painted at, which its `rendered` reports to a host that reads it (`paintSize`).
import type {FrameSize, HostMessage, RendererMessage} from '../protocol.js'
import {pixelSteps} from '../constants.js'

/** What `paintedSize` follows: the frame's current size, and whether a resize is still to be painted. */
export interface PaintedSize {
  /**
   * The size the frame was last painted at, or undefined where the document can't say (no viewport): its size when
   * the renderer connected, then after each resize once painted. Never read live: a frame's viewport changes before
   * its `resize` reaches the renderer, which on a busy machine can be seconds later, and until then it shows what it
   * drew at its old size.
   */
  current: () => FrameSize | undefined
  /**
   * The resize still to be painted, numbered from 1 in the order the frame heard of them, or undefined when the frame
   * has painted since its last: a paint acknowledged meanwhile may be of the size before.
   */
  resizing: () => number | undefined
  dispose: () => void
}

const round = (value: number) => Math.round(value * pixelSteps) / pixelSteps

/** The document's viewport, or undefined where it has none to measure. */
function viewport(view: Window): FrameSize | undefined {
  const {innerWidth: width, innerHeight: height} = view
  if (!Number.isFinite(width) || !Number.isFinite(height) || width < 0 || height < 0) return undefined
  return {width: round(width), height: round(height)}
}

/**
 * Calls `callback` once the frame has painted: after its second animation frame, the first being the rendering that
 * paints what was laid out before it. Unlike `afterPaint`, with no fallback timer: a frame the browser throttles, which
 * runs no animation frames, hasn't painted. Returns a function that cancels it.
 */
export function afterFrames(callback: () => void, view: Window): () => void {
  let second = 0
  const first = view.requestAnimationFrame(() => {
    second = view.requestAnimationFrame(callback)
  })
  return () => {
    view.cancelAnimationFrame(first)
    view.cancelAnimationFrame(second)
  }
}

/**
 * Follows the size of a renderer's frame (its document's viewport) as the frame is painted. A resize is painted only
 * in the frame's next rendering, so from the frame's `resize` until it has painted since (`afterFrames`, which
 * `schedule` stands for) the size last painted is still the one before: an acknowledgement in between reports that
 * one, and a host that waits for a paint at the frame's size waits for the next. Once the frame has painted, the size
 * it had at that `resize` is the size painted, never one read later, which a resize not yet heard of may have changed;
 * then `repainted` is called with that resize's number, so the renderer can acknowledge that paint. A resize heard of
 * before the last was painted supersedes it: only the last is painted.
 */
export function paintedSize(
  view: Window,
  schedule: (callback: () => void) => () => void,
  repainted: (resize: number) => void,
): PaintedSize {
  let painted = viewport(view)
  let pending: (() => void) | undefined
  let resizes = 0
  let unpainted: number | undefined
  const resized = () => {
    pending?.()
    const size = viewport(view)
    resizes += 1
    const resize = resizes
    unpainted = resize
    pending = schedule(() => {
      pending = undefined
      unpainted = undefined
      painted = size
      repainted(resize)
    })
  }
  // Captured, so it runs before a renderer's own `resize` listeners, and its paint callback before theirs: a renderer
  // that acknowledges once a resize is painted (the kit) reports the new size.
  view.addEventListener('resize', resized, {capture: true})
  return {
    current: () => painted,
    resizing: () => unpainted,
    dispose() {
      pending?.()
      pending = undefined
      unpainted = undefined
      view.removeEventListener('resize', resized, {capture: true})
    },
  }
}

/**
 * Whether to acknowledge again after a painted resize, now, from `ConnectOptions.acknowledgeResizes`: always when
 * absent, never when `false`, else as the function says.
 */
export function resizesAcknowledged(option: false | (() => boolean) | undefined): () => boolean {
  if (typeof option === 'function') return option
  return () => option !== false
}

/** What `paintAcknowledgements` posts through and reads. */
export interface AcknowledgementOptions {
  post: (message: RendererMessage) => void
  /** The latest `init` the host sent, if any. */
  latestInit: () => HostMessage | undefined
  /** Whether to acknowledge the last paint again now that a resize is painted (`ConnectOptions.acknowledgeResizes`). */
  again: () => boolean
  /** Calls back once the frame has painted (`afterFrames`); returns a function that cancels it. */
  schedule: (callback: () => void) => () => void
}

/** One paint acknowledgement, as `rendered` posts it without its size. */
export interface Acknowledgement {
  progress: number
  generation?: number
}

/** Whether `paint` is of an earlier `init` than `latest` (by the generations they echo). */
function older(paint: Acknowledgement, latest: Acknowledgement | undefined): boolean {
  if (paint.generation === undefined || latest?.generation === undefined) return false
  return paint.generation < latest.generation
}

/**
 * Posts a renderer's paint acknowledgements (`rendered`) with the size its frame was painted at (`paintedSize`), to a
 * host whose latest `init` sets `paintSize` (hosts before it refuse a `rendered` that carries a size). Once the frame
 * has painted after a resize, it acknowledges the latest document's last paint again when `again` says to, and always when that acknowledgement
 * was made while that same resize was still to be painted, so reported the size from before: a renderer's own paint
 * callback can run before the one that records the new size, and the paint it acknowledged was at the new size. An
 * acknowledgement made while an earlier resize was to be painted says nothing of a later one, which superseded it: the
 * renderer may still be laying that one out.
 */
export function paintAcknowledgements(
  view: Window,
  {post, latestInit, again, schedule}: AcknowledgementOptions,
): {acknowledge: (paint: Acknowledgement) => void; dispose: () => void} {
  const sizing = () => {
    const latest = latestInit()
    return latest?.type === 'init' && latest.paintSize === true
  }
  let acknowledged: Acknowledgement | undefined
  // The resize that was still to be painted when the last acknowledgement was made, if one was.
  let early: number | undefined
  const painted = paintedSize(view, schedule, resize => {
    if ((early === resize || again()) && acknowledged && sizing()) acknowledge(acknowledged)
  })
  function acknowledge(paint: Acknowledgement) {
    // A paint of an earlier document, acknowledged late, is never the one acknowledged again: the host drops it.
    if (!older(paint, acknowledged)) {
      acknowledged = paint
      early = painted.resizing()
    }
    const size = sizing() ? painted.current() : undefined
    post({type: 'rendered', ...paint, ...(size ? {size} : {})})
  }
  return {acknowledge, dispose: painted.dispose}
}
