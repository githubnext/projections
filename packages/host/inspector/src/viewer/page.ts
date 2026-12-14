import type {InspectorHandle, InspectorSummary} from '../control.js'
import type {ViewerState} from './state.js'
import {hexRadix, pageIdBytes} from '../constants.js'

type View = NonNullable<ReturnType<InspectorHandle['view']>>

/** Whether the state's selection and mode took. */
export interface Applied {
  generation: number
  selection: boolean
  mode: boolean
  found: boolean
  /** Latches once the page shows the state; after that, a difference is the person's doing, and is reported. */
  settled: boolean
}

/** What a viewer page has of the view state, and what it has applied of it. */
export interface ViewerPage {
  /** The page's ID, which its reports carry. */
  id: string
  state: ViewerState | undefined
  handle: InspectorHandle | null
  /** What this page has applied of the state: its pair, scenario and refresh. */
  shown: {key: string; refresh: number} | undefined
  applied: Applied
}

/**
 * Whether the state is the echo of one of the page's own reports, as the server says. Its selection and mode are what
 * the page already showed, and applying them would undo what the person has done since (a mode clicked before the echo
 * arrived).
 */
export const echoes = (page: ViewerPage, state: ViewerState) => state.reportedBy === page.id

export const pairKey = (value: ViewerState) =>
  JSON.stringify([value.projection, value.before ?? null, value.after ?? null, value.scenario ?? null, value.document ?? null])

export function unapplied(generation: number): Applied {
  return {generation, selection: false, mode: false, found: false, settled: false}
}

/** Latches `settled` once the applied state is what the page shows. */
export function settle(page: ViewerPage, view: View | null) {
  const {state, applied} = page
  if (applied.settled || !state?.projection || applied.generation !== state.generation || !applied.selection || !applied.mode) return
  const mode = state.mode
  // An echo of the page's own report is shown, whatever the person has changed since: that change is reported next.
  const modeShown = echoes(page, state) || !mode || !view?.comparing || !view.availableModes.includes(mode as never) || view.mode === mode
  const selectionShown = !applied.found || (view?.selectedRow?.id ?? null) === (state.selection ?? null)
  applied.settled = modeShown && selectionShown
}

/**
 * The page's random ID, which its viewer counts open pages by. Not `crypto.randomUUID`, which only a secure context
 * has: a page framed by an app whose own document isn't one (a custom scheme, plain http) is not, though its own
 * loopback origin is. `getRandomValues` works in every context.
 */
export function pageId(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(pageIdBytes)), byte => byte.toString(hexRadix).padStart(2, '0')).join('')
}

/** Whether the page shows the view settled (see `viewerMark`), and when not yet, the renderer it waits for or why it can't. */
export interface ViewerMark {
  mark: 'busy' | 'painting' | 'failed' | 'ready'
  /** The renderer's title, while it hasn't painted (`painting`) or once it stopped (`failed`). */
  renderer?: string
  /** Why it can't show the view (`failed`). */
  error?: string
}

/**
 * Whether the page shows the view settled: `busy` until it shows the state, extracted (or failed, or needing trust)
 * and with its renderer built; then, presenting the extraction, `painting` until its renderer has painted it (the
 * signal `--png` waits for too), or `failed` when the renderer stopped. A renderer still loading would otherwise be
 * captured as its loading placeholder. While playing, the frames chase the playhead, so loading is all it waits for.
 */
export function viewerMark(settled: boolean, status: InspectorSummary['status'], view: View | null): ViewerMark {
  if (!settled || !(status === 'ok' || status === 'failed' || status === 'trust')) return {mark: 'busy'}
  if (status !== 'ok' || !view?.renderer) return {mark: 'ready'}
  const renderer = view.renderer.title
  if (view.paint === 'failed') {
    const stopped = Object.values(view.panes).find(pane => pane.status === 'failed')
    return {mark: 'failed', renderer, error: `The ${renderer} renderer stopped: ${stopped?.message ?? 'unknown failure'}`}
  }
  const painting = view.paint === 'loading' || (view.paint === 'painting' && !view.playing)
  return painting ? {mark: 'painting', renderer} : {mark: 'ready'}
}

/**
 * Marks the document `data-projections-viewer` with the page's `viewerMark` (`projections view screenshot --page`
 * waits for `ready`), with `data-projections-viewer-renderer` and `-error` saying what it waits for or why it can't.
 */
export function markReady(viewer: ViewerPage, handle: InspectorHandle, build: string | undefined) {
  const {mark, renderer, error} = viewerMark(viewer.applied.settled && build !== 'building', handle.summary().status, handle.view())
  const data = document.documentElement.dataset
  if (data.projectionsViewer !== mark) data.projectionsViewer = mark
  if (renderer) data.projectionsViewerRenderer = renderer
  else delete data.projectionsViewerRenderer
  if (error) data.projectionsViewerError = error
  else delete data.projectionsViewerError
}
