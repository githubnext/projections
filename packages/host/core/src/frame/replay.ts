import type {
  AnnotationMark,
  FilterPayload,
  HostMessage,
  InitPayload,
  RendererCapabilities,
  RendererOptions,
} from '@githubnext/projections-renderer-sdk/protocol'

/** A `select` message: an item, and a property of it when `path` is set. */
export const selectMessage = (id: string | null, path: string | undefined): HostMessage => ({
  type: 'select',
  id,
  ...(path === undefined ? {} : {path}),
})

/** What the host set for a renderer, kept so a renderer that becomes ready later gets it too. */
export interface FrameState {
  init: InitPayload
  /** The init's generation, which the renderer's `rendered` echoes. */
  generation: number
  options: RendererOptions
  selection: string | null
  selectionPath: string | undefined
  marks: AnnotationMark[]
  hovered: string | null
  filtering: FilterPayload | undefined
}

/**
 * The `init` a renderer is sent: the comparison's change `context` only to a renderer that declares the `context`
 * capability, as a renderer that checks comparisons against an older schema rejects it.
 */
export function initMessage(init: InitPayload, capabilities: RendererCapabilities | undefined, generation: number): HostMessage {
  if (init.mode !== 'comparison' || capabilities?.context || !init.comparison.changes.some(change => change.context)) {
    return {type: 'init', generation, paintSize: true, ...init}
  }
  const changes = init.comparison.changes.map(({context: _context, ...change}) => change)
  return {type: 'init', generation, paintSize: true, ...init, comparison: {...init.comparison, changes}}
}

/**
 * The annotation marks a renderer is sent, as its capabilities accept them: without their `shape` for one that doesn't
 * declare `annotationShapes` (an older renderer, whose strict parser would reject the whole message), which draws them
 * round as before.
 */
export function marksFor(marks: readonly AnnotationMark[], capabilities: RendererCapabilities): AnnotationMark[] {
  if (capabilities.annotationShapes) return [...marks]
  return marks.map(({shape: _shape, ...mark}) => mark)
}

/**
 * The messages that bring a renderer that just became ready up to date: the presented documents, then the state set
 * while it loaded that its capabilities accept.
 */
export function replay(state: FrameState, capabilities: RendererCapabilities): HostMessage[] {
  const messages: HostMessage[] = [initMessage(state.init, capabilities, state.generation)]
  if (Object.keys(state.options).length) messages.push({type: 'options', options: state.options})
  if (state.selection !== null) messages.push(selectMessage(state.selection, state.selectionPath))
  if (state.marks.length && capabilities.annotations) messages.push({type: 'annotations', items: marksFor(state.marks, capabilities)})
  if (state.hovered !== null && capabilities.hover) messages.push({type: 'hover', id: state.hovered})
  if (state.filtering && capabilities.filter) messages.push({type: 'filter', ...state.filtering})
  return messages
}
