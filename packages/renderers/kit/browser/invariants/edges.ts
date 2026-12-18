/**
 * The relationships a renderer draws: every route it marks `data-projections-route` (the kit's graph canvas marks
 * every relationship it draws, and the database, dependency-injection and GitHub Actions renderers theirs). For
 * Playwright specs that drive a renderer in a real host frame: `measureEdges` runs inside the renderer document (pass
 * it to `locator.evaluate`), so it must stay self-contained: no imports or closures.
 */
export interface EdgeMeasurement {
  /** Its key as drawn: `data-edge-key`, or a database link's `data-link-key`. */
  id: string
  /** The cards it runs between. */
  from: string
  to: string
  /** The opacity a viewer sees: its own times its ancestors'. */
  opacity: number
}

export function measureEdges(root: Element): EdgeMeasurement[] {
  const opacityOf = (element: Element) => {
    let value = 1
    for (let node: Element | null = element; node; node = node.parentElement) {
      const attribute = node.getAttribute('opacity')
      value *= Number(attribute ?? getComputedStyle(node).opacity)
    }
    return value
  }
  return [...root.querySelectorAll<HTMLElement | SVGElement>('[data-projections-route]')].map(route => ({
    id: route.dataset.edgeKey ?? route.dataset.linkKey ?? route.dataset.entityId ?? '',
    from: route.dataset.from ?? route.dataset.fromId ?? '',
    to: route.dataset.to ?? route.dataset.toId ?? '',
    opacity: opacityOf(route),
  }))
}
