import {
  arrowHead,
  arrowHeadReach,
  joinSplines,
  lineSpline,
  orthogonalSpline,
  briefMiddle,
  sBend,
  sTurn,
  type RouteOptions,
  splinePath,
  type Point,
  type Spline,
} from '@githubnext/projections-renderer-kit'
import type {FrameLink} from './frame.js'
import {cubicPoints, pointEpsilon} from './constants.js'

/**
 * The kit's arrowhead where a link reaches its principal column: links enter
 * a table's side horizontally, moving right into a left side and left into a
 * right side. Its painted tip stops `outset` outside the side, on the outer
 * edge of the table's border, touching it without covering it: none for the
 * view's tables, whose edges (their borders, restyled by rings) are inside them.
 */
export function linkHead(link: FrameLink, outset = 0) {
  const direction = {x: link.sides[1] === 'left' ? 1 : -1, y: 0}
  const end = link.points.at(-1)!
  return arrowHead({x: end.x - direction.x * outset, y: end.y}, direction)
}

/**
 * A link's route as the kit draws every relationship: between ranks, one S
 * (stubs perpendicular to the tables' sides, quarter-circle turns and a
 * vertical run, see `sBend`) per gap, straight through a rank it crosses; in a
 * gutter lane or a loop back to its own table, quarter-circle corners. Either
 * way its turns take the kit's one radius (`orthogonalSpline`) and it ends
 * with a straight lead-in along the arrowhead's axis.
 */
export function linkRoute(link: Pick<FrameLink, 'points' | 'sides' | 'shape' | 'tracks'>): Spline {
  const points = link.points
  if (link.shape === 'orthogonal') {
    // Leaves its side, runs along a lane and comes back: drawn as every route is, then the lead-in into its side.
    const end = points.at(-1)!
    const lead = {x: end.x - (link.sides[1] === 'left' ? 1 : -1) * arrowHeadReach, y: end.y}
    return joinSplines(orthogonalSpline([...points.slice(0, -1), lead]), lineSpline(lead, end))
  }
  const axis = {x: link.sides[0] === 'left' ? -1 : 1, y: 0}
  let route: Spline = [points[0]!]
  for (let index = 0; index + 1 < points.length; index += 2) {
    const from = points[index]!,
      to = points[index + 1]!
    const last = index + 2 === points.length
    const options = {lead: last, joined: index > 0}
    const bend = sBend(from, to, axis, {...options, track: keptTrack(from, to, axis, options, link.tracks[index / 2] ?? 0)})
    // A gap too short along the axis for an S's turns, as while cards close it: the whole link drawn square at once.
    if (!bend) return squareRoute(points)
    if (index > 0) route = joinSplines(route, lineSpline(route.at(-1)!, from))
    route = joinSplines(route, bend)
  }
  return route
}

/**
 * The track an S between ranks is drawn on: `track`, or nearer its gap's middle where a brief S (`briefMiddle`) on it
 * would tighten its bends, as while moving cards close the gap. A layout sizes its gaps for the track it asked for.
 */
function keptTrack(from: Point, to: Point, axis: Point, options: RouteOptions, track: number): number {
  const turn = track ? sTurn(from, to, axis, {...options, track}) : undefined
  if (!turn?.brief) return track
  return track + briefMiddle(turn.across, turn.band[0], turn.band[1], turn.middle) - turn.middle
}

/**
 * How many of `route`'s points come before its straight run into the arrowhead: the lead-in and any straight stub on
 * its line before it, back to the last turn. An S's last turn can stop short of the lead-in by a stub of a unit or two
 * (as a scope switch moves a row), and drawn as a piece of its own, a stub that short reads as part of the turn.
 */
function beforeLeadIn(route: Spline): number {
  const end = route.at(-1)
  const onLine = (point: {y: number}) => end !== undefined && Math.abs(point.y - end.y) <= pointEpsilon
  let start = route.length - 1 - cubicPoints
  while (start >= cubicPoints && route.slice(start - cubicPoints, start).every(onLine)) start -= cubicPoints
  return start + 1
}

/** A link's shaft: its route, cut at the middle of its arrowhead's base, its straight run into the arrowhead one piece. */
export function linkPath(link: FrameLink, outset = 0): string {
  if (!link.points.length) return ''
  const route = linkRoute(link)
  const head = linkHead(link, outset)
  const shaft = route.slice(0, beforeLeadIn(route))
  return splinePath(joinSplines(shaft, lineSpline(shaft.at(-1) ?? head.base, head.base)))
}

/**
 * A link between ranks drawn when a gap is too short along the axis for an S's turns (see `sTurn`): its jog in each gap
 * halfway across it, every turn the kit's one radius wherever the runs either side hold it, since a turn may take room
 * from the straight run through the rank before it (only a short jog is a brief S), and never a diagonal line.
 */
function squareRoute(points: readonly Point[]): Spline {
  const polyline: Point[] = points.slice(0, 1)
  for (let index = 0; index + 1 < points.length; index += 2) {
    const [from, to] = [points[index], points[index + 1]]
    if (!from || !to) continue
    const middle = (from.x + to.x) / 2
    polyline.push({x: middle, y: from.y}, {x: middle, y: to.y}, to)
  }
  return orthogonalSpline(polyline, {lead: arrowHeadReach})
}
