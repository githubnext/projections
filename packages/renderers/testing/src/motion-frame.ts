// One frame of a recording of where things are drawn, as the probe records it.

/**
 * One animation frame of a recording (the probe's `motionStart` and `motionRead`): when it was drawn, ms from the
 * recording's start, and each item drawn near the view (`data-entity-id`, a repeat of an ID keyed `id#1`, and so on)
 * by its box on screen, CSS px: `[x, y, width, height]`.
 */
export interface MotionFrame {
  /** When it was drawn, ms from the recording's start. */
  ms: number
  /** Each item's box on screen, CSS px: `[x, y, width, height]`, by its key. */
  items: Record<string, [number, number, number, number]>
  /**
   * Each routed link drawn (`data-projections-route`), by its key, as its drawn line's path data: recorded only when
   * the recording asks for routes (`motionStart`'s `routes`), for `link-shape`.
   */
  routes?: Record<string, string>
  /** The keys of the routes in `routes` that declare they are drawn square (`data-projections-route-shape`). */
  squareRoutes?: string[]
  /** The keys of items drawn part-transparent, fading in or out (`motionFadingOpacity`). */
  fading?: string[]
  /**
   * The item each named drawing draws (`data-entity-id`), by its key, where the key names a drawing of it (a link between
   * these rows, say): drawn another way from one frame to the next, it is still drawn.
   */
  drawings?: Record<string, string>
  /**
   * The keys of items the frame before drew whose element this frame still draws, without naming it (`data-entity-id`
   * taken off, as a key marker the new scope keeps but no longer counts as its constraint): still drawn, not gone.
   */
  unnamed?: string[]
  /**
   * The keys of items drawn inside a picture the renderer moves itself (under the SDK's `ownViewChange`), whose size
   * it moves too: the kit's page glide moves the rest by where they are, not how big.
   */
  own?: string[]
  /**
   * The labels drawn and visible near the view (`data-projections-label`), each by its key, as its box on screen, CSS
   * px: `[x, y, width, height]`, where any are.
   */
  labels?: Record<string, [number, number, number, number]>
  /** The keys of labels drawn part-transparent, fading out or in with their relationships (`motionFadingOpacity`). */
  fadingLabels?: string[]
}
