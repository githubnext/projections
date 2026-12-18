// The attributes the interactions controller reads and sets on a renderer's elements.

/** Attribute the controller sets on every element of the entity the host says is hovered. */
export const hoveredAttribute = 'data-projections-hovered'
/**
 * Marks the entity element that is one visual unit (a card, a table) when
 * entity elements nest inside it. The SDK rings units (see `rings.ts`);
 * nested parts are tinted by the renderer, never ringed.
 */
export const unitAttribute = 'data-projections-unit'
/** Attribute the controller sets on every entity element the host's filter excludes. */
export const filteredAttribute = 'data-projections-filtered'
/**
 * Attribute a renderer may set on an item (or an ancestor) to choose the corner its annotation badge straddles:
 * `top-left` (default), `top-right`, `bottom-left` or `bottom-right`.
 */
export const annotationAnchorAttribute = 'data-projections-annotation-anchor'
/** The corners an annotation badge can straddle, the values of `annotationAnchorAttribute`. */
export const annotationAnchors = ['top-left', 'top-right', 'bottom-left', 'bottom-right'] as const
/** One of `annotationAnchors`. */
export type AnnotationAnchor = (typeof annotationAnchors)[number]
/**
 * Marks the element inside an item whose box its annotation badge straddles, in place of the item's own box: for an
 * item whose box is a poor place for it, such as a relationship's line, the corners of whose box can lie on other
 * relationships. The corner is still the item's (`annotationAnchorAttribute`).
 */
export const annotationAtAttribute = 'data-projections-annotation-at'
/** Attribute that names a scroll container for mirroring between panes. */
export const scrollAttribute = 'data-projections-scroll'
/** Attribute the controller sets on every entity element the host has annotated (`annotations`). */
export const annotatedAttribute = 'data-projections-annotated'
/** Attribute that carries the annotated item's selection ID on each annotation badge. */
export const annotationAttribute = 'data-projections-annotation'
/** Marks an item selected elsewhere while it pulses. */
export const pulseAttribute = 'data-projections-pulse'
/**
 * The event the controller dispatches on a scroll container (the document's scroller for the document) as soon as it
 * has scrolled it for the host: to reveal a selection from the host, or to mirror the host's `scroll`. It doesn't
 * bubble, and comes before the `scroll` event the browser fires later. A renderer that places its own view, keeping it
 * at an opening until the person scrolls, counts it as the view moved: a re-render placing the opening again after
 * it would undo the host's scroll.
 */
export const hostScrollEvent = 'projections-host-scroll'
/**
 * Set by the controller on the renderer's root to the item the renderer says it shows selected (`setSelected`, which a
 * renderer calls once it has rendered its selection; the kit's `useInteractions` does), and empty while it shows none.
 * Absent until the renderer first says. A check that selects an item from the host waits for it, so it measures what
 * the renderer drew for that selection rather than what it drew before.
 */
export const selectionAttribute = 'data-projections-selection'

/** Sets or removes a boolean attribute, touching the element only when it changes. */
export function toggle(element: Element, name: string, on: boolean) {
  if (on === element.hasAttribute(name)) return
  if (on) element.setAttribute(name, '')
  else element.removeAttribute(name)
}
