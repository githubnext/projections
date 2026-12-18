// A route as its runs along each axis and the turns between them, for morphs that keep runs on their axes.
import type {Point} from '../edge-arrows.js'
import type {Spline} from '../splines.js'
import {cubicPoints, positionTolerance, segmentPoints} from '../constants.js'

/** A run along the x axis, one along the y axis, or a turn. */
export type PieceKind = 'x' | 'y' | 'turn'

/** A stretch of a route: its segments (its start, then three points each), all of one kind. */
export interface RoutePiece {
  kind: PieceKind
  spline: Point[]
}

/** The kind of one cubic segment: a run when every point of it is on one line along an axis, else a turn. */
function kindOf(segment: Spline): PieceKind | undefined {
  const [first] = segment
  if (!first) return undefined
  const along = (axis: 'x' | 'y') => segment.every(point => Math.abs(point[axis] - first[axis]) <= positionTolerance)
  const [vertical, horizontal] = [along('x'), along('y')]
  // A segment of no length has no kind: it joins the stretch it is in.
  if (vertical && horizontal) return undefined
  if (vertical) return 'y'
  return horizontal ? 'x' : 'turn'
}

/** A route as its runs and turns, each a stretch of its own segments; consecutive segments of one kind are one piece. */
export function piecesOf(route: Spline): RoutePiece[] {
  const pieces: RoutePiece[] = []
  let pending: Point[] = []
  for (let index = 0; index + segmentPoints < route.length; index += segmentPoints) {
    const segment = route.slice(index, index + cubicPoints)
    const kind = kindOf(segment)
    const last = pieces.at(-1)
    if (!kind) {
      if (last) last.spline.push(...segment.slice(1))
      else pending = pending.length ? [...pending, ...segment.slice(1)] : segment
      continue
    }
    if (last?.kind === kind) last.spline.push(...segment.slice(1))
    else {
      pieces.push({kind, spline: pending.length ? [...pending, ...segment.slice(1)] : segment})
      pending = []
    }
  }
  return pieces
}

/** A morph from one layout's route to the next's: its drawing at any mix of the move. */
export interface RouteMorphing {
  /** Its drawing `mix` of the way through the move; exactly either layout's route at either end. */
  at: (mix: number) => Spline
  /** How far any of its control points moves over the whole move, both axes together (see `morphStaysClear`). */
  travel: number
}
