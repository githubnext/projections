// The host's find and "changes only" settings, and the first focused item of a list scrolled into view.
import {useCallback, useEffect, useMemo, useState, type RefObject} from 'react'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {afterPaint} from '@githubnext/projections-renderer-sdk/client'
import {entityAliasesAttribute} from '@githubnext/projections-renderer-sdk/interactions'
import {opensFocusAttribute, placedAttribute} from '../../focus.js'
import {layoutFilter} from '../../scope-filter.js'

/**
 * What the host's latest filter lays out (`layoutFilter`), or undefined before it sends any: the same object while a
 * summary figure or find changes only what recedes.
 */
export function useHostFilter(message: FilterPayload | undefined): FilterPayload | undefined {
  // The host's latest filter, as `useRenderer` kept it from the first message (a subscription made after the client
  // connects can miss the one sent with the documents).
  const [seen, setSeen] = useState(message)
  const [filter, setFilter] = useState(() => (message ? layoutFilter(undefined, message) : undefined))
  if (message !== seen) {
    setSeen(message)
    if (message) setFilter(layoutFilter(filter, message))
  }
  return filter
}

/**
 * Whether the picture draws the item a focus request names (`id`), as its renderer tells its host
 * (`DrawnSize.focused`): an element of it (`data-entity-id`), or of a fold that presents it (`data-entity-aliases`), or
 * of one of `containers` (`focusContainers`), which the opening view opens on instead, is shown in the page under
 * `root` (`shows`) where the view opens on it (`opensOn`). It reads what was drawn, after every cap, scope and filter a
 * renderer applies, rather than what the model holds. Undefined when it is drawn only where the view may not show it.
 */
export function drawsFocus(
  root: ParentNode | null,
  id: string,
  containers: readonly string[],
  shows: (element: Element) => boolean = shown,
): boolean | undefined {
  if (!root) return false
  const wanted = new Set([id, ...containers])
  const drawn = [...root.querySelectorAll('[data-entity-id]')].filter(
    item => (wanted.has(item.getAttribute('data-entity-id') ?? '') || aliasesOf(item).some(alias => wanted.has(alias))) && shows(item),
  )
  if (drawn.some(opensOn)) return true
  // Drawn only where a renderer places its own view without opening it on the item: maybe out of view, so unsaid.
  return drawn.length ? undefined : false
}

/**
 * Whether the view opens on an element drawn for the focused item: one the shell reveals (outside any container that
 * places its own view, `placedAttribute`), or one in a container whose renderer opens on the item (`opensFocusAttribute`).
 */
function opensOn(element: Element): boolean {
  const placed = element.closest(`[${placedAttribute}]`)
  return !placed || placed.hasAttribute(opensFocusAttribute)
}

/**
 * Whether an element is shown: neither it nor anything round it is removed from the layout, hidden from assistive
 * technology or wholly transparent (a removed row kept, faded out, at After). Visibility isn't read: a stage that hides
 * its drawing until it is measured still draws what it will show.
 */
function shown(element: Element): boolean {
  if (element.closest('[aria-hidden="true"]')) return false
  const view = element.ownerDocument.defaultView
  if (!view) return true
  for (let node: Element | null = element; node; node = node.parentElement) {
    const style = view.getComputedStyle(node)
    if (style.display === 'none' || Number(style.opacity) === 0) return false
  }
  return true
}

/**
 * Opened on an item (`id`), whether the picture under `root` draws it (`drawsFocus`), read whenever the drawn report is
 * sent; nothing without an item.
 */
export function useFocusProbe(
  root: RefObject<HTMLElement | null>,
  id: string | undefined,
  containers: readonly string[] | undefined,
): () => boolean | undefined {
  return useCallback(() => (id === undefined ? undefined : drawsFocus(root.current, id, containers ?? [])), [root, id, containers])
}

/**
 * Opens a list on what it was asked to focus: once a document (or a new focus request) is painted, the first focused
 * element in document order that is out of view is scrolled to, a fifth of the way down its scroll container, so the
 * rows before it give it context. Where no focused item is drawn, the first of `containers` that is (`focusContainers`:
 * the items that hold a focused one, nearest first) is scrolled to instead. Content in a container that places its own
 * view (`placedAttribute`) is left alone.
 */
export function useOpeningReveal(
  root: RefObject<HTMLElement | null>,
  ids: ReadonlySet<string> | undefined,
  key: unknown,
  containers: readonly string[] = [],
): void {
  const wanted = useMemo(() => (ids ? [...ids].toSorted().join('\n') : ''), [ids])
  const fallback = containers.join('\n')
  useEffect(() => {
    const element = root.current
    if (!element || !wanted) return undefined
    return afterPaint(() => {
      const items = [...element.querySelectorAll('[data-entity-id]')].filter(item => !item.closest(`[${placedAttribute}]`))
      // An item a fold presents (`data-entity-aliases`) is found on the fold. Each item is read once, against sets.
      const focused = new Set(wanted.split('\n'))
      const named = (item: Element) =>
        focused.has(item.getAttribute('data-entity-id') ?? '') || aliasesOf(item).some(alias => focused.has(alias))
      const target = items.find(named) ?? nearestContainer(items, fallback)
      if (target) scrollOpen(target)
    })
  }, [root, wanted, fallback, key])
}

/**
 * The first drawn item, in `containers`' order (nearest first, newline-separated), that holds what a focus names:
 * each container's items found in one pass.
 */
function nearestContainer(items: readonly Element[], containers: string): Element | undefined {
  if (!containers) return undefined
  const order = containers.split('\n')
  const drawn = new Map<string, Element>()
  const wanted = new Set(order)
  for (const item of items) {
    for (const id of [item.getAttribute('data-entity-id') ?? '', ...aliasesOf(item)]) {
      if (wanted.has(id) && !drawn.has(id)) drawn.set(id, item)
    }
  }
  return order.map(id => drawn.get(id)).find(item => item !== undefined)
}

/** An element's `data-entity-aliases`: the other items it presents. */
function aliasesOf(element: Element): string[] {
  try {
    const parsed: unknown = JSON.parse(element.getAttribute(entityAliasesAttribute) ?? '[]')
    return Array.isArray(parsed) ? parsed.filter((alias): alias is string => typeof alias === 'string') : []
  } catch {
    return []
  }
}

/** Scrolls each container that hides `target` so it sits a fifth of the way down (and in view across). */
function scrollOpen(target: Element): void {
  const document = target.ownerDocument
  const view = document.defaultView
  if (!view) return
  for (
    let scroller = scrollerOf(view, target);
    scroller;
    scroller = scroller === document.scrollingElement ? null : scrollerOf(view, scroller)
  ) {
    const rect = target.getBoundingClientRect()
    const port =
      scroller === document.scrollingElement
        ? {top: 0, left: 0, width: view.innerWidth, height: view.innerHeight}
        : (() => {
            const box = scroller.getBoundingClientRect()
            return {
              top: box.top + scroller.clientTop,
              left: box.left + scroller.clientLeft,
              width: scroller.clientWidth,
              height: scroller.clientHeight,
            }
          })()
    if (rect.top < port.top || rect.bottom > port.top + port.height) scroller.scrollTop += rect.top - port.top - port.height / 5
    if (rect.left < port.left || rect.right > port.left + port.width) scroller.scrollLeft += rect.left - port.left - port.width / 5
  }
}

/** The nearest ancestor that scrolls, up to the document's scrolling element. */
function scrollerOf(view: Window, element: Element): Element | null {
  const document = element.ownerDocument
  for (let parent = element.parentElement; parent && parent !== document.body; parent = parent.parentElement) {
    const style = view.getComputedStyle(parent)
    const scrolls = (value: string) => value === 'auto' || value === 'scroll'
    if (
      (scrolls(style.overflowY) && parent.scrollHeight > parent.clientHeight + 1) ||
      (scrolls(style.overflowX) && parent.scrollWidth > parent.clientWidth + 1)
    ) {
      return parent
    }
  }
  return document.scrollingElement
}
