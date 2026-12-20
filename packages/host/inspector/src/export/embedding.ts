// The embedding bridge in an exported page (`--html`): a page that frames the file in a sandboxed, cross-origin frame
// can mark its items with comment counts, focus one, follow the selection and theme it
// (docs/contracts/embedding-bridge.md). The bridge listens from the moment the page's script runs, so a `hello` sent
// when the frame loads is heard, and answers once the view presents the document.
import {createEmbeddingBridge, type EmbeddingBridge, type EmbeddingWindow} from '@githubnext/projections-host'
import type {ComparisonDocument, ExtractionDocument} from '@githubnext/projections-schemas'
import type {InspectorHandle} from '../control.js'

/** The extraction document that names a document's projection: itself, or a comparison's `after`. */
const named = (document: ExtractionDocument | ComparisonDocument): ExtractionDocument =>
  document.format === 'projections.comparison' ? document.after : document

/** The commits a document presents: a comparison's two sides, or one extraction's as `after`. */
export function documentRevisions(document: ExtractionDocument | ComparisonDocument): {before?: string; after?: string} {
  if (document.format === 'projections.comparison') {
    return {before: document.before.provenance.revision.commit, after: document.after.provenance.revision.commit}
  }
  return {after: document.provenance.revision.commit}
}

/** The bridge, and how the page hands it the view once it is mounted. */
export interface ExportEmbedding {
  bridge: EmbeddingBridge
  /** The document the page presents, and the mounted Inspector's handle, once it has one. */
  attach: (document: ExtractionDocument | ComparisonDocument, handle: Promise<InspectorHandle>) => void
}

/** Starts the embedding bridge in `win`, the exported page's window; it does nothing until the framing page says hello. */
export function exportEmbedding(win: EmbeddingWindow): ExportEmbedding {
  let presented: ExtractionDocument | ComparisonDocument | undefined
  let handle: InspectorHandle | undefined
  const listeners = new Set<() => void>()
  const notify = () => {
    for (const listener of Array.from(listeners)) listener()
  }
  const bridge = createEmbeddingBridge({
    window: win,
    view: {
      projection() {
        if (!presented) return undefined
        const {id, title} = named(presented).projection
        return {id, title}
      },
      revisions: () => (presented ? documentRevisions(presented) : {}),
      controller: () => handle?.view() ?? null,
      subscribe(listener) {
        listeners.add(listener)
        return () => {
          listeners.delete(listener)
        }
      },
      digests: targets => (handle ? handle.targetDigests(targets) : Promise.resolve(targets.map(() => undefined))),
    },
  })
  return {
    bridge,
    attach(document, mounted) {
      presented = document
      void mounted.then(shown => {
        handle = shown
        shown.onViewChange(notify)
        notify()
      })
    },
  }
}
