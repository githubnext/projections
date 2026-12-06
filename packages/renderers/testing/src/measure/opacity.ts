// How opaque an element is drawn: its own opacity and its ancestors'.

/**
 * Each element's effective opacity, while one measurement reads a document it doesn't change: an element's is its
 * parent's times its own, so a walk over a large document reads each element's style once rather than once for each
 * of its descendants.
 */
export type OpacityCache = Map<Element, number>

/** An element's opacity times its ancestors', 0 under `display: none`. */
export function effectiveOpacity(element: Element, cache: OpacityCache = new Map()): number {
  let value = cache.get(element)
  if (value === undefined) {
    const style = getComputedStyle(element)
    const parent = element.parentElement
    value = style.display === 'none' ? 0 : Number(style.opacity) * (parent ? effectiveOpacity(parent, cache) : 1)
    cache.set(element, value)
  }
  return value
}
