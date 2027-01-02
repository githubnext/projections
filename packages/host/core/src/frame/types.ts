import type {RendererDocumentOpener} from './documents.js'
import type {
  AnchorRect,
  ControlValue,
  DetailsSection,
  DrawnSize,
  FrameSize,
  InitPayload,
  ProgressPayload,
  RendererCapabilities,
  RendererControl,
  RendererLegend,
  RendererOptions,
  RendererSummary,
  ScrollPosition,
} from '@githubnext/projections-renderer-sdk/protocol'
import type {RendererDocuments} from '../registry.js'

/**
 * A renderer frame's lifecycle: `loading` until its renderer reports ready, then `ready`; `failed` when it reports an
 * error, misses the ready timeout or navigates its frame, and `disposed` once its host disposes it. Both are final.
 */
export type RendererFrameStatus = 'loading' | 'ready' | 'failed' | 'disposed'

/** Something the frame controller observed. Renderer messages are validated before they appear here. */
export type RendererFrameEvent =
  | {type: 'ready'; capabilities: RendererCapabilities}
  /** The renderer painted `progress`, at its frame's `size` when it reports one (renderers before `FrameSize` don't). */
  | {type: 'rendered'; progress: number; size?: FrameSize}
  /** The frame's size, CSS px, as the host lays it out: once it is mounted, and whenever it changes. */
  | {type: 'resized'; size: FrameSize}
  /** The frame became visible: after the renderer's first `rendered` or `error`, or when it never acknowledges painting. */
  | {type: 'revealed'}
  /** `path` is a property of the item, when the renderer draws properties. */
  | {type: 'select'; id: string | null; path?: string}
  | {type: 'height'; px: number}
  /** The shape (width / height) of the content the renderer fits to its stage. */
  | {type: 'aspect'; ratio: number}
  /** The frame width, CSS px, that draws the renderer's content whole at its own size. */
  | {type: 'width'; px: number}
  | {type: 'steps'; ends: number[]; slots?: number}
  | {type: 'open'; path: string; line?: number}
  | {type: 'hover'; id: string | null}
  /** Where an entity is drawn, in the frame's viewport (CSS px), or `null` when it isn't visible. */
  | {type: 'anchor'; id: string; rect: AnchorRect | null}
  /** The person scrolled a container in the renderer. */
  | ({type: 'viewport'} & ScrollPosition)
  /** The renderer replaced its declared controls. */
  | {type: 'controls'; controls: RendererControl[]}
  /** The person set a declared control from the renderer's content (a sortable column header, say). */
  | {type: 'control'; id: string; value: ControlValue}
  /** The person activated the annotation marker on an item. */
  | {type: 'annotation'; id: string}
  /** The renderer's legend for the host to draw; no items clears it. */
  | ({type: 'legend'} & RendererLegend)
  /** The renderer's words for the host's summary bar; no items returns it to the host's words. */
  | ({type: 'summary'} & RendererSummary)
  /** The unchanged items the renderer draws in the Changes scope beyond the host's: none are hidden. */
  | {type: 'scope'; context: string[]}
  /** How much the renderer draws now, after its folds and the Changes scope (`DrawnSize`). */
  | ({type: 'drawn'} & DrawnSize)
  /** The renderer's own details of a selected item (`id`), for the host's details of it; no sections for none. */
  | {type: 'details'; id: string; sections: DetailsSection[]}
  /** The renderer reported an error. Its frame keeps running. */
  | {type: 'error'; message: string}
  /** The host stopped the renderer: it timed out, navigated away or flooded the host. */
  | {type: 'failed'; message: string}
  /** A message from the frame was dropped because it was malformed, oversized or over the rate limit. */
  | {type: 'rejected'; reason: 'invalid' | 'oversized' | 'rate-limited'}

/**
 * The options of a `RendererFrame`: where to mount the sandboxed frame, which bundle to load, the state to send it
 * first, and how its events come back.
 */
export interface RendererFrameOptions {
  /** Element the frame is appended to. */
  container: HTMLElement
  /** Renderer bundle entry (its `index.html`). */
  url: string | URL
  /** Accessible name of the frame, for example `Graph renderer`. */
  title: string
  init: InitPayload
  progress?: ProgressPayload
  selection?: string | null
  options?: RendererOptions
  onEvent?: (event: RendererFrameEvent) => void
  readyTimeoutMs?: number
  /** Time to wait for a `rendered` acknowledgement before sending a newer progress anyway. */
  acknowledgementTimeoutMs?: number
  /**
   * Built-in renderer documents for a renderer that nests them (`document-request`), usually
   * `builtinRendererDocuments` of the host's catalog. Omitted, every request is refused.
   */
  builtinDocuments?: RendererDocuments
  /** Defaults to the container's window. */
  window?: Window
  /**
   * Fill the container's height instead of following the renderer's requested
   * content height; the renderer then scrolls inside the frame.
   */
  fill?: boolean
  /**
   * Start held: kept but not shown, so the renderer is sent nothing to draw until `setHeld(false)` (see
   * `RendererFrame.setHeld`). Default false.
   */
  held?: boolean
  /**
   * Opens the renderer's document as a Blob URL, for when the frame's document loads but its renderer doesn't answer
   * (an embedding browser that refuses to load the URL into a sandboxed frame): the frame then loads that document
   * instead, once. By default the page's (`setRendererDocuments`); `null` never does.
   */
  documents?: RendererDocumentOpener | null
  /**
   * The channel nonce passed in the frame's URL fragment: 16 to 128 letters, digits, `_` or `-`. By default a fresh
   * one for each frame. A host that shows one frame at a time and loads many in turn, such as a check run, can give
   * each the same channel, kept secret like the default: their documents then share one address, so the browser keeps
   * the renderer's compiled code once rather than once per frame, and starts the next frame from it. Messages are
   * still admitted only from the frame's own window.
   */
  channel?: string
}
