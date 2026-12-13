// The renderer's entity elements: finding an item's, marking them hovered, filtered and annotated, and measuring
// where annotated items are visible.
import type {AnchorRect} from '../protocol.js'
import {annotatedAttribute, annotationAtAttribute, filteredAttribute, hoveredAttribute, toggle} from './attributes.js'
import {visibleMark, visibleRect} from './geometry.js'
import {elementsPresenting, entityIds} from '../entity-aliases.js'

/** The entity elements in `root`: those with `attribute`, the selection ID, apart from any `excluded` (badges). */
export interface Entities {
  root: HTMLElement
  attribute: string
  excluded: (node: Node | null) => boolean
}

/** The item an event target belongs to in the renderer, if any. */
export function entityOf({root, attribute}: Entities, target: EventTarget | null): string | null {
  const element = target instanceof Element ? target.closest(`[${attribute}]`) : null
  return element && root.contains(element) ? element.getAttribute(attribute) : null
}

/** An item's elements, those that present it as an alias too (`entityAliasesAttribute`), in document order. */
export function elementsOf({root, attribute, excluded}: Entities, id: string): Element[] {
  return elementsPresenting(root, attribute, id).filter(element => !excluded(element))
}

/**
 * Marks the elements the filter excludes (`isVisible`) and those annotated (`isAnnotated`), each item receding once:
 * - An element holding one the filter keeps isn't marked, as receding it would recede what it holds: only the parts it
 *   leaves out recede (a card whose registration a summary figure names stays, and its other lines recede).
 * - Inside a marked element, nothing is: it recedes with it (a table's columns with the table), not twice.
 */
export function markFiltered(entities: Entities, isVisible: (id: string) => boolean, isAnnotated: (id: string) => boolean) {
  const {root, attribute, excluded} = entities
  const elements = [...root.querySelectorAll(`[${attribute}]`)].filter(element => !excluded(element))
  const holding = new Set<Element>()
  // An element is kept, and annotated, when any item it presents is: its own or an alias.
  const kept = (element: Element) => entityIds(element, attribute).some(isVisible)
  for (const element of elements) {
    if (!kept(element)) continue
    for (let parent = element.parentElement; parent && parent !== root && !holding.has(parent); parent = parent.parentElement) {
      holding.add(parent)
    }
  }
  // Elements in document order, so each one's enclosing entity is decided before it.
  const receding = new Set<Element>()
  for (const element of elements) {
    const enclosing = element.parentElement?.closest(`[${attribute}]`)
    const within = !!enclosing && receding.has(enclosing)
    if (within || (!kept(element) && !holding.has(element))) receding.add(element)
    toggle(element, filteredAttribute, !within && receding.has(element))
    toggle(element, annotatedAttribute, entityIds(element, attribute).some(isAnnotated))
  }
}

/** Marks the hovered item's elements, and only those, hovered. */
export function markHovered(entities: Entities, hovered: string | null) {
  const {root, attribute} = entities
  for (const element of root.querySelectorAll(`[${hoveredAttribute}]`)) {
    if (!hovered || !entityIds(element, attribute).includes(hovered)) element.removeAttribute(hoveredAttribute)
  }
  if (!hovered) return
  for (const element of elementsOf(entities, hovered)) {
    if (!element.hasAttribute(hoveredAttribute)) element.setAttribute(hoveredAttribute, '')
  }
}

/**
 * The element an item's annotation badge straddles: the first inside the item's element marked `annotationAtAttribute`
 * that is its own (not an item's nested in it), else the item's element itself.
 */
export function annotationAnchorOf(element: Element, attribute: string): Element {
  for (const candidate of element.querySelectorAll(`[${annotationAtAttribute}]`)) {
    if (candidate.closest(`[${attribute}]`) === element) return candidate
  }
  return element
}

/** Where an item's badge goes: the box it straddles, and the item's element that has it, whose corner and clipping it takes. */
export interface BadgeAnchor {
  rect: AnchorRect
  element: Element
}

/**
 * Where each visible annotated item is (`anchors`, reported to the host) and where its badge goes (`badges`, the box of
 * `annotationAnchorOf`), from one pass over the entity elements in document order.
 */
export function annotatedRects(
  entities: Entities,
  view: Window,
  isAnnotated: (id: string) => boolean,
  isVisible: (id: string) => boolean,
  clips: Map<Element, boolean>,
): {anchors: Map<string, AnchorRect>; badges: Map<string, BadgeAnchor>} {
  const {root, attribute, excluded} = entities
  const anchors = new Map<string, AnchorRect>()
  const badges = new Map<string, BadgeAnchor>()
  for (const element of root.querySelectorAll(`[${attribute}]`)) {
    if (excluded(element)) continue
    // An element's own ID and its aliases each badge where it is. The host's anchor is an item's first visible
    // element; its badge goes on the first whose point is visible too (a rewired relationship's other route).
    for (const id of entityIds(element, attribute)) {
      if (!isAnnotated(id) || (anchors.has(id) && badges.has(id)) || !isVisible(id)) continue
      const rect = visibleRect(view, element, clips)
      if (!rect) continue
      if (!anchors.has(id)) anchors.set(id, rect)
      if (badges.has(id)) continue
      const at = annotationAnchorOf(element, attribute)
      const badge = at === element ? rect : visibleMark(view, at, clips)
      if (badge) badges.set(id, {rect: badge, element})
    }
  }
  return {anchors, badges}
}

/** Where an item is visible: its first element that is, or `null`. */
export function itemRect(entities: Entities, view: Window, id: string, clips: Map<Element, boolean>): AnchorRect | null {
  return (
    elementsOf(entities, id)
      .map(element => visibleRect(view, element, clips))
      .find(value => value !== null) ?? null
  )
}
