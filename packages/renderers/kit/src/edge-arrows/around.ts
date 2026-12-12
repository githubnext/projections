// A `boxEdge` arrow round the cards in its way on their grid, or, when none clears them, the one that overlaps them least.
import {arrowHeadLength} from '../arrowhead.js'
import type {ArrowBox, Point} from '../edge-arrows.js'
import {sampleSpline} from '../splines.js'
import type {ArrowBoundary} from './boundaries.js'
import type {BlockedBoxEdge, BoxEdge} from './box-edge.js'
import {contains} from './boxes.js'
import {gapTolerance, candidateReachMax, candidateReachMin, candidateReachShare, roundCornerRadius, tightCornerRadius} from './constants.js'
import {flowingRoute} from './flowing.js'
import {gapRuns} from './gaps.js'
import {routeAroundCards, type GapCentring} from './grid.js'
import {finishArrow, roundedRoute} from './paths.js'

/** Points along a polyline every 2 units, its corners included. */
function alongCourse(course: readonly Point[]): Point[] {
  return course.flatMap((point, index) => {
    const next = course[index + 1]
    if (!next) return [point]
    const steps = Math.max(1, Math.ceil(Math.hypot(next.x - point.x, next.y - point.y) / 2))
    return Array.from({length: steps}, (_, step) => ({
      x: point.x + ((next.x - point.x) * step) / steps,
      y: point.y + ((next.y - point.y) * step) / steps,
    }))
  })
}

/** How many times a course of straight legs turns: its corners, not the grid lines it passes straight through. */
function turnsOf(course: readonly Point[]): number {
  return course.filter((point, index) => {
    const before = course[index - 1],
      after = course[index + 1]
    if (!before || !after) return false
    const across = (before.x - point.x) * (after.y - point.y) - (before.y - point.y) * (after.x - point.x)
    return Math.abs(across) > gapTolerance
  }).length
}

/** A finished arrow without the spline it was drawn from. */
const withoutSpline = ({spline: _spline, ...arrow}: ReturnType<typeof finishArrow>): BoxEdge => arrow

/** How far apart a blocked route's candidates are sampled to tell which cards they cross, in px along the curve. */
export const overlapSpacing = 2

/** Where an arrow may leave or arrive on a card's box, and the direction it goes from there. */
export interface Contact {
  point: Point
  direction: Point
}

/** The places an arrow may leave its source and arrive at its target, the preferred first. */
export interface Contacts {
  source: readonly Contact[]
  target: readonly Contact[]
}

/**
 * The arrow round `boxes` on their grid (see `routeAroundCards`), flowing (`curved`) or with rounded corners, from the
 * first contacts that have a course: keeping to the boundaries down the middle of the gaps between them (`centring`),
 * failing that keeping to them anywhere in their gaps, and failing that round the cards alone. Undefined when no
 * course clears the cards. Its runs through gaps are `gaps`, for `gapLanes`.
 */
export function aroundCards(
  boxes: ArrowBox[],
  obstacles: ArrowBox[],
  contacts: Contacts,
  style: 'curved' | 'orthogonal',
  {
    boundaries,
    own,
    keeps,
    centring,
  }: {
    boundaries: readonly ArrowBoundary[]
    own: ReadonlySet<ArrowBoundary>
    keeps: (samples: readonly Point[]) => boolean
    centring: GapCentring
  },
): BoxEdge | undefined {
  // Keeping to the boundaries before not; and each pair of contacts centred, then uncentred, before the next pair, so
  // the renderer's ports are kept wherever a course from them keeps to the boundaries.
  for (const kept of boundaries.length ? [boundaries, []] : [[]]) {
    for (const target of contacts.target) {
      for (const source of contacts.source) {
        const plain = routeAroundCards(source.point, target.point, source.direction, target.direction, boxes, kept, own)
        const centred = kept.length
          ? routeAroundCards(source.point, target.point, source.direction, target.direction, boxes, kept, own, centring)
          : undefined
        // A straight shaft between aligned ports is kept: centring never bends one, which only the renderer aligning its
        // ports moves onto a gap's line (`gapAlignedPort`). Any other course is centred where it can be.
        const route = plain && turnsOf(plain) === 0 ? plain : (centred ?? plain)
        if (!route) continue
        const base = {x: target.point.x + target.direction.x * arrowHeadLength, y: target.point.y + target.direction.y * arrowHeadLength}
        const course = [...route.slice(0, -1), base]
        const shaft = route === plain && turnsOf(route) === 0
        const gaps = kept.length ? gapRuns(course, centring.gaps).map(run => (shaft ? {...run, fixed: true} : run)) : []
        // A course through a gap is drawn as it runs, its corners rounded: a flowing curve would leave the gap's line.
        const flowing =
          style === 'curved' && !gaps.length
            ? flowingRoute(route, base, source.direction, target.direction, obstacles, samples => !kept.length || keeps(samples))
            : undefined
        // The whole course, its first and last legs too, keeps to the boundaries, or the next contacts are tried.
        if (!flowing && kept.length && !keeps(alongCourse(course))) continue
        return {
          // Corners kept tight beside a boundary's outline, so a rounded corner never cuts across its gutter.
          d: flowing ?? roundedRoute(route, base, style === 'orthogonal' || kept.length ? tightCornerRadius : roundCornerRadius),
          start: source.point,
          end: target.point,
          base,
          ...(gaps.length ? {gaps} : {}),
        }
      }
    }
  }
  return undefined
}

/**
 * Nothing clears the cards: the direct arrow, or one from another side, whichever overlaps the obstacles least. Each
 * is sampled every `overlapSpacing` px along its curve, so no card it crosses falls between two samples.
 */
export function leastOverlap(
  obstacles: readonly ArrowBox[],
  contacts: Contacts,
  direct: {route: BoxEdge; samples: Point[]},
): BlockedBoxEdge {
  const candidates = [direct]
  for (const target of contacts.target) {
    for (const source of contacts.source) {
      const distance = Math.hypot(target.point.x - source.point.x, target.point.y - source.point.y)
      const reach = Math.min(candidateReachMax, Math.max(candidateReachMin, distance * candidateReachShare))
      const c1 = {x: source.point.x + source.direction.x * reach, y: source.point.y + source.direction.y * reach}
      const c2 = {x: target.point.x + target.direction.x * reach, y: target.point.y + target.direction.y * reach}
      candidates.push({
        route: withoutSpline(finishArrow(source.point, c1, c2, target.point)),
        samples: sampleSpline([source.point, c1, c2, target.point], overlapSpacing),
      })
    }
  }
  const scored = candidates.map(({route, samples}) => {
    const crossed = obstacles.flatMap((box, index) => (samples.some(point => contains(box, point)) ? [index] : []))
    const inside = samples.filter(point => obstacles.some(box => contains(box, point))).length
    return {route, crossed, inside}
  })
  const least = scored.reduce((best, next) =>
    next.crossed.length < best.crossed.length || (next.crossed.length === best.crossed.length && next.inside < best.inside) ? next : best,
  )
  return {blocked: true, least: least.route, crossed: least.crossed}
}
