// The frames of square routes' moves, as drawn from their corners (see `squareRoute`).
import type {Spline} from '../splines.js'

const drawnSquares = new WeakSet<Spline>()

/** Notes `route` as a frame of a square route's move, drawn from its corners. */
export function noteDrawnSquare(route: Spline): void {
  drawnSquares.add(route)
}

/**
 * Whether a route is a frame of a square route's move, drawn from its corners (`SquareRoute.draw`): its joins are
 * tangent by construction, so it is drawn as it is (`smoothJoins` leaves it be), however short its runs, and its last
 * run carries its arrowhead even when shorter than the lead-in (`arrowEnding`).
 */
export const isDrawnSquare = (route: Spline): boolean => drawnSquares.has(route)
