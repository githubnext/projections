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
  /** The keys of items drawn part-transparent, fading in or out (`motionFadingOpacity`). */
  fading?: string[]
  /**
   * The labels drawn and visible near the view (`data-projections-label`), each by its key, as its box on screen, CSS
   * px: `[x, y, width, height]`, where any are.
   */
  labels?: Record<string, [number, number, number, number]>
}
