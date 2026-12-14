// The host's find and "changes only" settings, and whether the picture draws the item a focus request names.
import {useCallback, useState, type RefObject} from 'react'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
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

/** An element's `data-entity-aliases`: the other items it presents. */
export function aliasesOf(element: Element): string[] {
  try {
    const parsed: unknown = JSON.parse(element.getAttribute(entityAliasesAttribute) ?? '[]')
    return Array.isArray(parsed) ? parsed.filter((alias): alias is string => typeof alias === 'string') : []
  } catch {
    return []
  }
}
