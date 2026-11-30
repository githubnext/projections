// The other selection IDs an entity element presents besides its own (`data-entity-aliases`).

/**
 * Attribute listing, as a JSON array of strings, the other selection IDs an entity element presents besides its own
 * (`data-entity-id`): one card drawn for two items, such as a NuGet project drawn on its one target framework's card.
 * The host's hover, selection, filter and annotations of an alias find the element as they find its own ID; what the
 * element reports (a click, a hover) is still its own ID.
 */
export const entityAliasesAttribute = 'data-entity-aliases'

/** An entity element's aliases (see `entityAliasesAttribute`); none when the attribute is absent or unreadable. */
export function entityAliases(element: Element): string[] {
  const value = element.getAttribute(entityAliasesAttribute)
  if (!value) return []
  try {
    const parsed: unknown = JSON.parse(value)
    return Array.isArray(parsed) ? parsed.filter((id): id is string => typeof id === 'string') : []
  } catch {
    return []
  }
}

/** An entity element's selection IDs: its own (in `attribute`), then its aliases; none when it has no own ID. */
export function entityIds(element: Element, attribute: string): string[] {
  const own = element.getAttribute(attribute)
  return own === null ? [] : [own, ...entityAliases(element)]
}

/** The elements in `scope` whose own ID (in `attribute`) or an alias is `id`, in document order. */
export function elementsPresenting(scope: ParentNode, attribute: string, id: string): Element[] {
  const name = CSS.escape(attribute)
  return [...scope.querySelectorAll(`[${name}="${CSS.escape(id)}"], [${name}][${entityAliasesAttribute}]`)].filter(element =>
    entityIds(element, attribute).includes(id),
  )
}
