import {customRendererPath, type ExtractionDocument} from '@githubnext/projections-schemas'
import {
  paintedAtFrameSize,
  paintState,
  unpaintedPane,
  type PaneKey,
  type UnpaintedPane,
  type useProjection,
} from '@githubnext/projections-host'
import type {SnapshotSettings} from './settings.js'

type Projection = ReturnType<typeof useProjection>
type Pane = Projection['panes'][PaneKey]

/** What decides whether the snapshot's frames show what was asked. */
export interface SnapshotState {
  projection: Projection
  settings: SnapshotSettings
  comparing: boolean
  requested: ExtractionDocument['projection']['renderer']
  /** Whether the custom renderer is served (or withheld) for this snapshot. */
  custom: boolean
  notice: string | undefined
  /** Why the built-in renderers couldn't load, if they couldn't: then no build of Projections is to blame. */
  catalogFailure?: string | undefined
  /** The shown panes' states. */
  panes: Pane[]
}

/** Why no renderer presents the snapshot, if none does. */
function rendererFailure({projection, settings, requested, custom, notice, catalogFailure}: SnapshotState): string | undefined {
  if (typeof requested !== 'string' && !settings.withheld && !custom) {
    return `The custom renderer ${customRendererPath(requested)} is not served for this snapshot`
  }
  if (!projection.renderer) {
    if (typeof requested === 'string' && catalogFailure !== undefined) return `The renderers couldn't load: ${catalogFailure}`
    return typeof requested === 'string'
      ? `The renderer "${requested}" is not available in this build of Projections`
      : (notice ?? 'No renderer can present this projection')
  }
  return undefined
}

/** A renderer that stopped or reported a problem in a pane. */
function paneFailure(title: string, panes: Pane[]): string | undefined {
  const stopped = panes.find(pane => pane.status === 'failed')
  if (stopped) return `The ${title} renderer stopped: ${stopped.message ?? 'unknown failure'}`
  const reported = panes.find(pane => pane.rendererErrors.length)
  if (reported) return `The ${title} renderer reported a problem: ${reported.rendererErrors.at(-1)}`
  return undefined
}

/**
 * A snapshot that failed: why, and, for a failure a capture can act on, its `kind`, which the page marks beside the
 * message (`markFailure`) so the CLI never reads the message's words: `mode-unavailable` when the renderer has no mode
 * the snapshot asked for.
 */
export interface SnapshotFailure {
  failure: string
  kind?: 'mode-unavailable'
}

/** A requested mode or progress the renderer doesn't have. */
function modeFailure(title: string, {projection, settings}: SnapshotState): SnapshotFailure | undefined {
  if (settings.mode && !projection.availableModes.includes(settings.mode)) {
    return {
      failure: `The ${title} renderer has no ${settings.mode} mode; it offers ${projection.availableModes.join(', ')}`,
      kind: 'mode-unavailable',
    }
  }
  if (settings.progress !== undefined && !projection.availableModes.includes('animated')) {
    return {
      failure: `--progress applies to animated comparisons; the ${title} renderer offers ${projection.availableModes.join(', ')} (use --mode)`,
    }
  }
  return undefined
}

/** Whether the snapshot failed (and why), is still waiting for its panes, or has painted what was asked. */
export function snapshotReadiness(state: SnapshotState): SnapshotFailure | 'waiting' | 'painted' {
  const assessed = assess(state)
  return typeof assessed === 'object' && 'waiting' in assessed ? 'waiting' : assessed
}

/**
 * What a snapshot that isn't ready yet waits for, which a capture that runs out of time names, or undefined when it
 * isn't waiting: the step of loading and painting it is held at (see `snapshotReadiness`).
 */
export function snapshotWaiting(state: SnapshotState): string | undefined {
  const assessed = assess(state)
  return typeof assessed === 'object' && 'waiting' in assessed ? assessed.waiting : undefined
}

/** Whether the snapshot failed, waits (and for what), or has painted what was asked: `snapshotReadiness`'s steps. */
function assess(state: SnapshotState): SnapshotFailure | {waiting: string} | 'painted' {
  const {projection, comparing, panes} = state
  const unrendered = rendererFailure(state)
  if (unrendered) return {failure: unrendered}
  const title = projection.renderer!.title
  const failure = paneFailure(title, panes)
  if (failure) return {failure}
  const loading = panes.find(pane => pane.status !== 'ready')
  if (loading) return {waiting: loadingWaiting(loading, state)}
  if (panes.some(pane => !pane.capabilities)) return {waiting: "its renderer hasn't said what it can draw yet"}
  const unavailable = comparing ? modeFailure(title, state) : undefined
  if (unavailable) return unavailable
  // The renderer's capabilities may still move the stage to its own default mode.
  if (comparing && !projection.availableModes.includes(projection.mode)) {
    return {waiting: `the stage is still in ${projection.mode} mode, which its renderer doesn't offer`}
  }
  // Every shown pane has painted what it was asked, for the document it has now (`paintState`). Animated waits for the
  // exact progress requested, not the controller's, which a step can snap to its end.
  const asked = {...projection, progress: state.settings.progress ?? 1}
  if (paintState(asked) !== 'painted') {
    const unpainted = unpaintedPane(asked)
    return {waiting: unpainted ? paintWaiting(unpainted) : 'its renderer is still loading'}
  }
  // At the size its frame has now: a frame the page grew after its renderer painted shows the old drawing until the
  // renderer paints again, which on a busy machine can take seconds (`paintedAtFrameSize`).
  if (panes.every(paintedAtFrameSize)) return 'painted'
  else return {waiting: sizeWaiting(panes) ?? 'its renderer has not painted at the size its frame has now'}
}

/**
 * What a pane that isn't ready yet waits for: its renderer loading or, once the renderer has said what it can draw, the
 * paint whose acknowledgment reveals its frame, then the page showing that frame (`paneLifecycle`).
 */
function loadingWaiting(pane: Pane, {projection, settings}: SnapshotState): string {
  if (!pane.capabilities) return 'its renderer is still loading'
  const unpainted = unpaintedPane({...projection, progress: settings.progress ?? 1})
  if (unpainted) return paintWaiting(unpainted)
  else return "its renderer has painted, and the page hasn't shown its frame yet"
}

/** What a pane that hasn't acknowledged painting what it was asked waits for: the progress, and what it last acknowledged. */
function paintWaiting({key, expected, rendered, earlier}: UnpaintedPane): string {
  const pane = key === 'main' ? 'its renderer' : `its ${key} pane's renderer`
  const what = expected === undefined ? 'its paint' : `painting progress ${expected}`
  return `${pane} hasn't acknowledged ${what}; ${lastAcknowledged(rendered, earlier)}`
}

/** What a pane last acknowledged painting: nothing, a paint of an earlier document, or a progress. */
function lastAcknowledged(rendered: number | undefined, earlier: boolean): string {
  if (rendered === undefined) return 'it has acknowledged no paint'
  else if (earlier) return `its last acknowledgement, of progress ${rendered}, was of an earlier document`
  else return `it last acknowledged progress ${rendered}`
}

/**
 * Why a snapshot whose panes have painted what was asked still waits, when it is for a pane painted at a size its frame
 * no longer has (`paintedAtFrameSize`): the size it was painted at and the frame's, which a capture that runs out of
 * time names.
 */
export function sizeWaiting(panes: readonly Pane[]): string | undefined {
  const pane = panes.find(shown => !paintedAtFrameSize(shown))
  if (!pane?.renderedSize || !pane.frameSize) return undefined
  const size = ({width, height}: {width: number; height: number}) => `${Math.round(width)}x${Math.round(height)}`
  const frame = pane.resizedSincePaint ? 'the frame has been resized since, to' : 'the frame is'
  return `its renderer last painted its frame at ${size(pane.renderedSize)} px, and ${frame} ${size(pane.frameSize)} px`
}
