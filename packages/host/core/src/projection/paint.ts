import type {InitPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {twoPaneMode, type ComparisonMode} from '../modes.js'
import type {PaneKey, ProjectionController, ProjectionOptions, RendererStatus} from './types.js'
import type {PaneState} from '../pane.js'
import {frameSizeTolerance, progressEpsilon} from '../constants.js'

/**
 * Whether the renderer frames show what the controller asks: `none` without a renderer; `loading` or `failed` while a
 * shown pane is; `painting` while a pane hasn't yet acknowledged painting the progress it was sent; `painted` once every
 * shown pane has (in two-pane modes the before pane its start and the after pane its end, in Animated the current
 * progress).
 */
export type PaintState = 'none' | 'loading' | 'failed' | 'painting' | 'painted'

/**
 * The frames' paint state for a controller's renderer, mode, progress and panes (see `PaintState`). With the stage's
 * `init`, an acknowledgement of an earlier one (the frames haven't caught up with a new mode or subject yet) doesn't
 * count.
 */
export function paintState(
  projection: Pick<ProjectionController, 'renderer' | 'comparing' | 'mode' | 'progress' | 'panes'> & {stage?: {init: InitPayload}},
): PaintState {
  const {renderer, mode, panes} = projection
  if (!renderer) return 'none'
  const shown = shownPanes(mode).map(key => panes[key])
  if (shown.some(pane => pane.status === 'failed')) return 'failed'
  if (shown.some(pane => pane.status === 'loading')) return 'loading'
  if (unpaintedPane(projection)) return 'painting'
  else return 'painted'
}

/** The panes `mode` shows: in two-pane modes the before and after panes, else the main one. */
function shownPanes(mode: ComparisonMode): PaneKey[] {
  return twoPaneMode(mode) ? ['before', 'after'] : ['main']
}

/**
 * The progress the pane `key` is to have painted: the before pane its start and the after pane its end; the main pane,
 * comparing in Animated, the current progress, and otherwise any.
 */
function expectedProgress(key: PaneKey, comparing: boolean, mode: ComparisonMode, progress: number): number | undefined {
  if (key === 'before') return 0
  else if (key === 'after') return 1
  else if (comparing && mode === 'animated') return progress
  else return undefined
}

/** A shown pane that hasn't acknowledged painting what it was asked (see `unpaintedPane`). */
export interface UnpaintedPane {
  key: PaneKey
  /** The progress it is to have painted, or undefined when any will do. */
  expected: number | undefined
  /** The progress it last acknowledged painting, or undefined when it has acknowledged none. */
  rendered: number | undefined
  /** Whether its last acknowledgement was of an earlier `init` than the stage's, which doesn't count. */
  earlier: boolean
}

/**
 * The first shown pane that hasn't acknowledged painting the progress it was asked, for the document it has now (see
 * `paintState`): what it was asked and what it last acknowledged. Undefined once every shown pane has.
 */
export function unpaintedPane(
  projection: Pick<ProjectionController, 'comparing' | 'mode' | 'progress' | 'panes'> & {stage?: {init: InitPayload}},
): UnpaintedPane | undefined {
  const {comparing, mode, progress, panes} = projection
  const init = projection.stage?.init
  for (const key of shownPanes(mode)) {
    const pane = panes[key]
    const earlier = Boolean(init && pane.renderedInit && pane.renderedInit !== init)
    const rendered = earlier ? undefined : pane.rendered
    const expected = expectedProgress(key, comparing, mode, progress)
    if (rendered === undefined || (expected !== undefined && Math.abs(rendered - expected) >= progressEpsilon)) {
      return {key, expected, rendered: pane.rendered, earlier}
    }
  }
  return undefined
}

/**
 * Whether a pane's last paint acknowledgement was painted at the size its frame has now (within `frameSizeTolerance`):
 * a frame the host resized after its renderer painted shows the old drawing until the renderer has painted again, and a
 * renderer on a busy machine can take seconds to; so does one resized away and back since (`resizedSincePaint`), which
 * may still show what it drew in between. A host that captures the frame waits for this as well as for
 * `paintState`. A renderer that reports no size (before `FrameSize`), or a frame not yet laid out, can't say
 * otherwise, so counts as painted at its size.
 */
export function paintedAtFrameSize(pane: Pick<PaneState, 'renderedSize' | 'frameSize' | 'resizedSincePaint'>): boolean {
  const {renderedSize: painted, frameSize: frame} = pane
  if (!painted || !frame) return true
  if (pane.resizedSincePaint) return false
  return Math.abs(painted.width - frame.width) <= frameSizeTolerance && Math.abs(painted.height - frame.height) <= frameSizeTolerance
}

/** What `onPainted` reports: the mode and progress the frames settled on. */
export interface Painted {
  mode: ComparisonMode
  progress: number
}

/** What the status events are worked out from, after each change. */
export interface StatusView {
  status: RendererStatus
  paint: PaintState
  playing: boolean
  mode: ComparisonMode
  progress: number
}

/** The events a host is told: `onRendererStatusChange` and `onPainted` (see `ProjectionOptions`). */
export type StatusEvents = Pick<ProjectionOptions, 'onRendererStatusChange' | 'onPainted'>

/**
 * Tells the embedder when the renderer status changes (`onRendererStatusChange`, with the first status too) and when
 * the frames settle on what is shown while paused (`onPainted`, once each time they get there), so a host waits on the
 * core instead of observing the view's DOM. Without a framework: call the returned function with each new view.
 */
export function createStatusEvents(): (view: StatusView, events: StatusEvents) => void {
  let last: {status: RendererStatus; settled: string | undefined} | undefined
  return ({status, paint, playing, mode, progress}, events) => {
    const settled = paint === 'painted' && !playing ? `${mode}|${progress}` : undefined
    const before = last
    last = {status, settled}
    if (before?.status !== status) events.onRendererStatusChange?.(status)
    if (settled !== undefined && before?.settled !== settled) events.onPainted?.({mode, progress})
  }
}
