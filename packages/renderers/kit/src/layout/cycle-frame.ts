// Coordinates along and across a layout's layers, for back edges and self-loops (see `routeCycles`).
import type {Point} from '../edge-arrows.js'
import type {Spline} from '../splines.js'
import type {LayoutEdge, RoutePorts} from './model.js'

/** A box by its centre, as `GraphLayout.points` and `sizes` give one. */
export interface Centred {
  x: number
  y: number
  width: number
  height: number
}

/** What `routeCycles` routes around and beside. */
export interface CycleRouting {
  direction: 'DOWN' | 'RIGHT'
  back: readonly LayoutEdge[]
  loops: readonly LayoutEdge[]
  /** Every card, block and boundary, by its centre. */
  boxes: ReadonlyMap<string, Centred>
  /** The boundaries among `boxes`: routes may cross them, but not their headings. */
  groups: ReadonlySet<string>
  /** The relationships laid out between the layers, with their bundles. */
  placed: readonly LayoutEdge[]
  /** Their routes and ports, which back edges and self-loops are added to. */
  routes: Map<string, Spline>
  ports: Map<string, RoutePorts>
}

/** A box's extent along the layers (`a0` to `a1`, in their direction) and across them (`c0` to `c1`). */
export interface Span {
  a0: number
  a1: number
  c0: number
  c1: number
}

/** A layout's coordinates along and across its layers: `along` grows in their direction, `across` toward the lanes. */
export interface Frame {
  along: (point: Point) => number
  across: (point: Point) => number
  at: (along: number, across: number) => Point
  span: (box: Centred) => Span
  /** A box's breadth across the layers. */
  breadth: (box: Centred) => number
}

/** The coordinates along and across the layers of a layout in `direction`. */
export function cycleFrame(direction: 'DOWN' | 'RIGHT'): Frame {
  const down = direction === 'DOWN'
  const along = (point: Point) => (down ? point.y : point.x)
  const across = (point: Point) => (down ? point.x : point.y)
  const breadth = (box: Centred) => (down ? box.width : box.height)
  return {
    along,
    across,
    at: (a, c) => (down ? {x: c, y: a} : {x: a, y: c}),
    breadth,
    span: box => {
      const length = down ? box.height : box.width
      return {
        a0: along(box) - length / 2,
        a1: along(box) + length / 2,
        c0: across(box) - breadth(box) / 2,
        c1: across(box) + breadth(box) / 2,
      }
    },
  }
}

/** Ports and the route's ends relative to its cards' centres, as `GraphLayout.ports` keeps them. */
export function cyclePorts(route: Spline, source: Point, target: Point): RoutePorts {
  const [start = source] = route,
    end = route.at(-1) ?? target
  return {from: {x: start.x - source.x, y: start.y - source.y}, to: {x: end.x - target.x, y: end.y - target.y}}
}
