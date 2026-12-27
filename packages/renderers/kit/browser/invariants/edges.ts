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
  /**
   * Points along its route every few pixels, in CSS pixels from the diagram's corner (as `measureCardBoxes` places
   * cards), when asked for (`measureEdges(root, true)`).
   */
  course?: {x: number; y: number}[]
}

/** A card drawn in full (opacity above 0.999), in CSS pixels from the diagram's corner. */
export interface CardBox {
  id: string
  left: number
  top: number
  right: number
  bottom: number
}

export function measureEdges(root: Element, courses = false): EdgeMeasurement[] {
  const opacityOf = (element: Element) => {
    let value = 1
    for (let node: Element | null = element; node; node = node.parentElement) {
      const attribute = node.getAttribute('opacity')
      value *= Number(attribute ?? getComputedStyle(node).opacity)
    }
    return value
  }
  // A view opened above its fit scrolls; positions are taken from the diagram's corner so scrolling never moves them.
  const origin = (root.querySelector('svg.graph, svg.fp-packing') ?? root).getBoundingClientRect()
  const courseOf = (route: Element) => {
    // Its shaft: the path it marks as its line, else its first path outside its definitions (an arrowhead marker's
    // triangle is a path too).
    const path =
      route.querySelector<SVGPathElement>('path[data-projections-edge="line"]') ??
      [...route.querySelectorAll<SVGPathElement>('path[d]')].find(candidate => !candidate.closest('defs'))
    const matrix = path?.getScreenCTM()
    if (!path || !matrix) return []
    const length = path.getTotalLength()
    const steps = Math.max(1, Math.ceil(length / 4))
    return Array.from({length: steps + 1}, (_, step) => {
      const point = path.getPointAtLength((length * step) / steps).matrixTransform(matrix)
      return {x: point.x - origin.left, y: point.y - origin.top}
    })
  }
  return [...root.querySelectorAll<HTMLElement | SVGElement>('[data-projections-route]')].map(route => ({
    id: route.dataset.edgeKey ?? route.dataset.linkKey ?? route.dataset.entityId ?? '',
    from: route.dataset.from ?? route.dataset.fromId ?? '',
    to: route.dataset.to ?? route.dataset.toId ?? '',
    opacity: opacityOf(route),
    ...(courses ? {course: courseOf(route)} : {}),
  }))
}

/**
 * The cards a frame draws in full, placed as `measureEdges` places routes' courses. Runs inside the renderer document,
 * so self-contained.
 */
export function measureCardBoxes(root: Element): CardBox[] {
  const origin = (root.querySelector('svg.graph, svg.fp-packing') ?? root).getBoundingClientRect()
  const opacityOf = (element: Element) => {
    let value = 1
    for (let node: Element | null = element; node && node !== root; node = node.parentElement) {
      value *= Number(node.getAttribute('opacity') ?? getComputedStyle(node).opacity)
    }
    return value
  }
  return [...root.querySelectorAll<HTMLElement | SVGGElement>('.graph-node:not(.graph-group), .hierarchy-row, .fp-node')]
    .filter(node => opacityOf(node) > 0.999)
    .map(node => {
      const rect = (node.querySelector('.node-surface, .fp-surface') ?? node).getBoundingClientRect()
      return {
        id: node.dataset.entityId ?? node.dataset.graphSynthetic ?? '',
        left: rect.left - origin.left,
        top: rect.top - origin.top,
        right: rect.right - origin.left,
        bottom: rect.bottom - origin.top,
      }
    })
}
