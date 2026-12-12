// The cheapest orthogonal course around cards, on the grid their edges make, and round the boundaries' outlines.
import {arrowHeadReach} from '../arrowhead.js'
import type {ArrowBox, Point} from '../edge-arrows.js'
import type {ArrowBoundary} from './boundaries.js'
import {boundaryLegCost, boundaryLines} from './boundary-costs.js'
import {departureStub, turnCost} from './constants.js'
import {gapLegCost, gapLine, gapSeamLines, type BoundaryGap} from './gaps.js'
import {clearance, crossesBox} from './boxes.js'

/** Gap centring on the grid (see `gapLegCost`): the gaps between boundaries, and the lanes routes take through them. */
export interface GapCentring {
  gaps: readonly BoundaryGap[]
  lanes: ReadonlyMap<string, number>
}

/** The grid lines gap centring adds across `axis`: each gap's centre line (or its lane), and the seams between gaps. */
const centringLines = (centring: GapCentring | undefined, axis: 'x' | 'y'): number[] =>
  centring
    ? [...centring.gaps.filter(gap => gap.across === axis).map(gap => gapLine(gap, centring.lanes)), ...gapSeamLines(centring.gaps, axis)]
    : []

/**
 * The cheapest orthogonal course from `start` to `end`, leaving and arriving along the given directions, round
 * `boxes` and keeping to `boundaries` (see `boundaryLegCost`; `own` are those holding its ends), and with `centring`,
 * down the middle of every gap between them it runs through (or its lane there). Undefined when none.
 */
export function routeAroundCards(
  start: Point,
  end: Point,
  startDirection: Point,
  endDirection: Point,
  boxes: ArrowBox[],
  boundaries: readonly ArrowBoundary[] = [],
  own: ReadonlySet<ArrowBoundary> = new Set(),
  centring?: GapCentring,
): Point[] | undefined {
  const departure = {x: start.x + startDirection.x * departureStub, y: start.y + startDirection.y * departureStub}
  // Far enough out that the last corner's curve ends before the arrowhead's straight lead-in begins.
  const arrival = {x: end.x + endDirection.x * arrowHeadReach * 2, y: end.y + endDirection.y * arrowHeadReach * 2}
  const xs = [
    ...new Set([
      departure.x,
      arrival.x,
      ...boxes.flatMap(box => [box.x - clearance, box.x + box.width + clearance]),
      ...boundaryLines(boundaries, 'x'),
      ...centringLines(centring, 'x'),
    ]),
  ].toSorted((a, b) => a - b)
  const ys = [
    ...new Set([
      departure.y,
      arrival.y,
      ...boxes.flatMap(box => [box.y - clearance, box.y + box.height + clearance]),
      ...boundaryLines(boundaries, 'y'),
      ...centringLines(centring, 'y'),
    ]),
  ].toSorted((a, b) => a - b)
  const point = (x: number, y: number): Point => ({x: xs[x]!, y: ys[y]!})
  const startX = xs.indexOf(departure.x),
    startY = ys.indexOf(departure.y)
  const endX = xs.indexOf(arrival.x),
    endY = ys.indexOf(arrival.y)
  const directions = [
    [1, 0],
    [0, 1],
    [-1, 0],
    [0, -1],
  ] as const
  // A direction's index in `directions`; half way round the list is the opposite one.
  const facing = (vector: Point) => directions.findIndex(([dx, dy]) => dx === Math.sign(vector.x) && dy === Math.sign(vector.y))
  const opposite = (direction: number) => (direction + directions.length / 2) % directions.length
  const initialDirection = facing(startDirection)
  // It arrives heading into the target, against the direction the target's face looks.
  const finalDirection = opposite(facing(endDirection))
  const key = (x: number, y: number, direction: number) => (x * ys.length + y) * directions.length + direction
  const previous = new Map<number, number>()
  const costs = new Map([[key(startX, startY, initialDirection), 0]])
  // Among boundaries the search is A*, by the distance left (every leg costs at least its length), since a boundary's
  // costs would otherwise send it over most of the grid; round cards alone it is the plain search it always was.
  const goal = point(endX, endY)
  const estimate = boundaries.length
    ? (x: number, y: number) => {
        const at = point(x, y)
        return Math.abs(at.x - goal.x) + Math.abs(at.y - goal.y)
      }
    : () => 0
  // Each leg's cost, found once: a leg is tried from either end, in each direction it may be entered.
  const legs = new Map<number, number>()
  const legCost = (x: number, y: number, nx: number, ny: number): number => {
    // By the leg and its direction: entering a boundary costs what leaving it doesn't.
    const id = ((Math.min(x, nx) * ys.length + Math.min(y, ny)) * 2 + (x === nx ? 1 : 0)) * 2 + (nx + ny > x + y ? 1 : 0)
    let found = legs.get(id)
    if (found === undefined) {
      const from = point(x, y),
        to = point(nx, ny)
      found = boxes.some(box => crossesBox(from, to, box))
        ? Infinity
        : (boundaries.length ? boundaryLegCost(from, to, boundaries, own, centring?.gaps) : 0) +
          (centring ? gapLegCost(from, to, centring.gaps, centring.lanes) : 0) +
          Math.abs(to.x - from.x) +
          Math.abs(to.y - from.y)
      legs.set(id, found)
    }
    return found
  }
  const frontier = new Frontier()
  frontier.push({x: startX, y: startY, direction: initialDirection, cost: 0, rank: estimate(startX, startY)})
  let finished: number | undefined
  while (frontier.size) {
    const current = frontier.pop()!
    const currentKey = key(current.x, current.y, current.direction)
    if (current.cost !== costs.get(currentKey)) continue
    if (current.x === endX && current.y === endY && current.direction === finalDirection) {
      finished = currentKey
      break
    }
    for (let direction = 0; direction < directions.length; direction++) {
      // Never straight back the way it came: a course that doubles back on itself folds over its own last leg.
      if (direction === opposite(current.direction)) continue
      const [dx, dy] = directions[direction]!
      const x = current.x + dx,
        y = current.y + dy
      if (x < 0 || x >= xs.length || y < 0 || y >= ys.length) continue
      const leg = legCost(current.x, current.y, x, y)
      if (leg === Infinity) continue
      const nextKey = key(x, y, direction)
      const cost = current.cost + leg + (direction === current.direction ? 0 : turnCost)
      if (cost >= (costs.get(nextKey) ?? Infinity)) continue
      costs.set(nextKey, cost)
      previous.set(nextKey, currentKey)
      frontier.push({x, y, direction, cost, rank: cost + estimate(x, y)})
    }
  }
  if (finished === undefined) return undefined
  const route: Point[] = []
  for (let current: number | undefined = finished; current !== undefined; current = previous.get(current)) {
    const cell = Math.floor(current / directions.length)
    route.push(point(Math.floor(cell / ys.length), cell % ys.length))
  }
  route.reverse()
  return [start, ...route, end]
}

interface Step {
  x: number
  y: number
  direction: number
  cost: number
  /** Its cost and an estimate of the cost left: the order the search takes steps in. */
  rank: number
}

/** Whether a step comes before another: lower rank, and of those as low the latest added. */
const before = (p: {step: Step; order: number}, q: {step: Step; order: number}): boolean =>
  p.step.rank < q.step.rank || (p.step.rank === q.step.rank && p.order > q.order)

/**
 * The steps still to take, lowest rank first, and of those as low the latest added: a binary heap, so a grid of many
 * cards and boundaries is searched quickly.
 */
class Frontier {
  private readonly heap: {step: Step; order: number}[] = []
  private added = 0

  get size(): number {
    return this.heap.length
  }

  push(step: Step): void {
    const heap = this.heap
    const item = {step, order: this.added++}
    let index = heap.length
    heap.push(item)
    while (index > 0) {
      const parent = (index - 1) >> 1
      const above = heap[parent]
      if (!above || !before(item, above)) break
      heap[index] = above
      index = parent
    }
    heap[index] = item
  }

  pop(): Step | undefined {
    const heap = this.heap
    const top = heap[0]
    const last = heap.pop()
    if (!top || !last || !heap.length) return top?.step
    let index = 0
    for (;;) {
      const left = heap[2 * index + 1],
        right = heap[2 * index + 2]
      const child = right && left && before(right, left) ? right : left
      if (!child || !before(child, last)) break
      const at = child === left ? 2 * index + 1 : 2 * index + 2
      heap[index] = child
      index = at
    }
    heap[index] = last
    return top.step
  }
}
