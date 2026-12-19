import {customRendererPath, type ExtractionDocument} from '@githubnext/projections-schemas'
import {paintedAtFrameSize, paintState, type PaneKey, type useProjection} from '@githubnext/projections-host'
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

/** A requested mode or progress the renderer doesn't have. */
function modeFailure(title: string, {projection, settings}: SnapshotState): string | undefined {
  if (settings.mode && !projection.availableModes.includes(settings.mode)) {
    return `The ${title} renderer has no ${settings.mode} mode; it offers ${projection.availableModes.join(', ')}`
  }
  if (settings.progress !== undefined && !projection.availableModes.includes('animated')) {
    return `--progress applies to animated comparisons; the ${title} renderer offers ${projection.availableModes.join(', ')} (use --mode)`
  }
  return undefined
}

/** Whether the snapshot failed (and why), is still waiting for its panes, or has painted what was asked. */
export function snapshotReadiness(state: SnapshotState): {failure: string} | 'waiting' | 'painted' {
  const {projection, comparing, panes} = state
  const unrendered = rendererFailure(state)
  if (unrendered) return {failure: unrendered}
  const title = projection.renderer!.title
  const failure = paneFailure(title, panes)
  if (failure) return {failure}
  if (panes.some(pane => pane.status !== 'ready' || !pane.capabilities)) return 'waiting'
  const unavailable = comparing ? modeFailure(title, state) : undefined
  if (unavailable) return {failure: unavailable}
  // The renderer's capabilities may still move the stage to its own default mode.
  if (comparing && !projection.availableModes.includes(projection.mode)) return 'waiting'
  // Every shown pane has painted what it was asked, for the document it has now (`paintState`). Animated waits for the
  // exact progress requested, not the controller's, which a step can snap to its end.
  if (paintState({...projection, progress: state.settings.progress ?? 1}) !== 'painted') return 'waiting'
  // At the size its frame has now: a frame the page grew after its renderer painted shows the old drawing until the
  // renderer paints again, which on a busy machine can take seconds (`paintedAtFrameSize`).
  return panes.every(paintedAtFrameSize) ? 'painted' : 'waiting'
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
