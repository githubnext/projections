import type {RouteMeasurement, RouteShape} from '../types.js'
import {effectiveOpacity, type OpacityCache} from './opacity.js'
import {routeCraft, strokeOf} from './route-craft.js'
import {shownOpacity} from './route-craft/constants.js'
import {routeShapeOf} from './route-shape.js'
import {offSystem} from './off-system.js'

/** A routed link drawn now (see `shownRoutes`). */
interface ShownRoute {
  key: string
  id: string
  d: string
  /** Whether it declares it is drawn square (`data-projections-route-shape="square"`, the kit's `routeMark`). */
  square?: boolean
}

/**
 * Each routed link drawn now: its key (its `data-entity-id`, else its `data-edge-key`, with `data-link-key` apart
 * where one relationship draws several links, and `#n` for a repeat), its ID, its drawn line's path data and whether
 * it declares it is square. A link fading in or out (at most `shownOpacity`) isn't drawn yet, so it is passed by, as is
 * one in a subtree marked off the design system (`offSystem`): its shape is the subtree's own (`link-shape` is a look
 * check).
 */
export function shownRoutes(root: Element = document.body): ShownRoute[] {
  const cache: OpacityCache = new Map()
  const routes: ShownRoute[] = []
  const seen = new Map<string, number>()
  const exempt = offSystem(root)
  for (const link of root.querySelectorAll('[data-projections-route]')) {
    if (exempt(link) || effectiveOpacity(link, cache) <= shownOpacity) continue
    const path = strokeOf(link, cache, exempt)
    const d = path?.getAttribute('d') ?? pointsPath(path)
    if (!d) continue
    const id =
      link.getAttribute('data-entity-id') ?? link.getAttribute('data-edge-key') ?? link.getAttribute('data-graph-synthetic') ?? 'a link'
    const part = link.getAttribute('data-link-key')
    const key = part === null || part === id ? id : `${id} ${part}`
    const repeat = seen.get(key) ?? 0
    seen.set(key, repeat + 1)
    const square = link.getAttribute('data-projections-route-shape') === 'square'
    routes.push({key: repeat ? `${key}#${repeat}` : key, id, d, ...(square ? {square} : {})})
  }
  return routes
}

/** The shape of each routed link's drawn line (see `routeShapeOf`), read from its path data: those whose shape breaks the kit's. */
function routeShapes(root: Element): RouteShape[] {
  return shownRoutes(root).flatMap(({id, d, square}) => {
    const shape = routeShapeOf(id, d)
    if (!shape) return []
    else if (square) return {...shape, square}
    else return shape
  })
}

/** A line or polyline's points as path data, so its shape reads the same as a path's. */
function pointsPath(shape: SVGGeometryElement | undefined): string | undefined {
  if (shape instanceof SVGLineElement) {
    return `M${shape.x1.baseVal.value},${shape.y1.baseVal.value} L${shape.x2.baseVal.value},${shape.y2.baseVal.value}`
  }
  if (shape instanceof SVGPolylineElement) {
    const points = [...shape.points].map(point => `${point.x},${point.y}`)
    return points.length ? `M${points.join(' L')}` : undefined
  }
  return undefined
}

/**
 * The routed links a renderer marks (`data-projections-route`): how many go around the cards, and each that had to
 * cross some (`crossing`), with the IDs of the cards it crosses (`data-projections-route-crosses`), those that crowd
 * their arrowhead or a boundary round cards (`craft`, see `routeCraft`) and those whose shape breaks the kit's
 * (`shape`, see `routeShapeOf`). A link drawn across cards hides what they say whatever its style, so `count` and
 * `crossing` (`link-routes`, a behavior check) include links in a subtree marked off the design system; `craft` and
 * `shape` (look checks) pass them by.
 */
export function linkRoutes(root: Element = document.body): RouteMeasurement {
  const routed = [...root.querySelectorAll('[data-projections-route]')]
  return {
    count: routed.length,
    crossing: routed
      .filter(element => element.getAttribute('data-projections-route') === 'crossing')
      .map(element => ({
        id: element.getAttribute('data-entity-id') ?? element.getAttribute('data-edge-key') ?? element.tagName.toLowerCase(),
        crosses: (element.getAttribute('data-projections-route-crosses') ?? '').split(' ').filter(Boolean),
      })),
    craft: routeCraft(root),
    shape: routeShapes(root),
  }
}
