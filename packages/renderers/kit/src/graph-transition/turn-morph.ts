/*
 * A route morphed run by run and turn by turn rather than by position along it: each drawing is cut into its runs
 * along the axis or across it and the turns between them, the runs of one drawing morph into the matching runs of the
 * other, so a run along an axis stays along it, and turns only one drawing has (a detour round a card that one layout
 * puts in the way) grow out of the end of the route they are nearer, or shrink back into it (see `padded-morph.ts`).
 * Either end of the move draws exactly that layout's route.
 */
import type {Point} from '../edge-arrows.js'
import {alignSplines, type Spline} from '../splines.js'
import {grownPoint, isGrown, lerpPoint, padSlots, type MorphSlot} from '../padded-morph.js'
import {pointTravel} from '../morph-clearance.js'
import {cubicPoints, segmentPoints} from '../constants.js'
import {piecesOf, type RouteMorphing, type RoutePiece} from './route-pieces.js'
import {hasLeadIn, smoothJoins} from './morph.js'

const kinds = (pieces: readonly RoutePiece[]) => pieces.map(piece => piece.kind).join(' ')

/**
 * A route's pieces with everything between two runs along its first run's axis (the way its layers go) made one turn:
 * so a jog drawn as one S in one layout and as two corners with a run between them in the other line up.
 */
function crossings(pieces: readonly RoutePiece[]): RoutePiece[] {
  const axis = pieces.find(piece => piece.kind !== 'turn')?.kind
  const merged: RoutePiece[] = []
  for (const piece of pieces) {
    const last = merged.at(-1)
    if (piece.kind !== axis && last?.kind === 'turn') last.spline.push(...piece.spline.slice(1))
    else merged.push({kind: piece.kind === axis ? piece.kind : 'turn', spline: [...piece.spline]})
  }
  return merged
}

/** One piece of a morph: each layout's slot (its own piece, or one only the other has), and both pieces split alike. */
interface Pair {
  a: MorphSlot<RoutePiece>
  b: MorphSlot<RoutePiece>
  /** Both pieces split into segments that correspond, where both layouts have it, to interpolate point by point. */
  aligned?: readonly [Spline, Spline]
}

/**
 * Every way the pieces of two bodies line up: one to one when they are the same kinds in the same order, else with the
 * pieces only the longer has before (at the start) and after (at the end) the shorter's, wherever the shorter's kinds
 * are a run of the longer's.
 */
function pairings(a: readonly RoutePiece[], b: readonly RoutePiece[]): Pair[][] {
  const fromShorter = a.length < b.length
  const [short, long] = fromShorter ? [a, b] : [b, a]
  const extra = long.length - short.length
  const found: Pair[][] = []
  for (let head = 0; head <= extra; head++) {
    if (kinds(long.slice(head, head + short.length)) !== kinds(short)) continue
    const padded = padSlots(short, head, extra - head)
    found.push(
      long.map((piece, index) => {
        const other = padded[index] ?? 'tail'
        const [slotA, slotB] = fromShorter ? [other, piece] : [piece, other]
        if (isGrown(slotA) || isGrown(slotB)) return {a: slotA, b: slotB}
        return {a: slotA, b: slotB, aligned: alignSplines(slotA.spline, slotB.spline)}
      }),
    )
  }
  return found
}

/** A route's body and, when it has one, its arrowhead's lead-in. */
const split = (route: Spline, leadIn: boolean): [Spline, Spline | undefined] =>
  leadIn ? [route.slice(0, -segmentPoints), route.slice(-cubicPoints)] : [route, undefined]

/** A morph from one layout's route to the next's, run by run and turn by turn. */
export type TurnMorph = RouteMorphing

/** The ends of a route's body: where it leaves its source and where its lead-in begins. */
function endsOf(body: Spline): [Point, Point] | undefined {
  const [start, end] = [body[0], body.at(-1)]
  return start && end ? [start, end] : undefined
}

/**
 * Every turn-by-turn morph from `a` to `b` (see the top of this file), one for each way their runs and turns line up,
 * then each way their runs along the layers line up with what lies between them morphed as one: none when neither
 * fits. A morph's control points each move steadily from one end to the other, but for the handles `smoothJoins` turns
 * at a join a flipping turn leaves sharp.
 */
export function turnMorphs(a: Spline, b: Spline): TurnMorph[] {
  const leadIn = hasLeadIn(a) && hasLeadIn(b)
  const [bodyA, tailA] = split(a, leadIn),
    [bodyB, tailB] = split(b, leadIn)
  const [endsA, endsB] = [endsOf(bodyA), endsOf(bodyB)]
  if (!endsA || !endsB) return []
  const [piecesA, piecesB] = [piecesOf(bodyA), piecesOf(bodyB)]
  // Run by run where the two have the same runs and turns, then layer by layer: the runs along the layers matched, and
  // what lies between each two morphed as one.
  const fine = pairings(piecesA, piecesB)
  const coarse =
    kinds(crossings(piecesA)) === kinds(piecesA) && kinds(crossings(piecesB)) === kinds(piecesB)
      ? []
      : pairings(crossings(piecesA), crossings(piecesB))
  return [...fine, ...coarse].map(pairs => {
    const padded = (mix: number): Spline => {
      const now: [Point, Point] = [lerpPoint(endsA[0], endsB[0], mix), lerpPoint(endsA[1], endsB[1], mix)]
      // A piece only one layout has keeps its offset from the end it grows out of, scaled by how far out it is.
      const grown = (piece: RoutePiece, side: 'head' | 'tail', then: readonly [Point, Point], share: number) => {
        const end = side === 'head' ? 0 : 1
        return piece.spline.map(point => grownPoint(point, then[end], now[end], {x: share, y: share}))
      }
      const points = ({a: slotA, b: slotB, aligned}: Pair): Point[] => {
        if (isGrown(slotA)) return isGrown(slotB) ? [] : grown(slotB, slotA, endsB, mix)
        if (isGrown(slotB)) return grown(slotA, slotB, endsA, 1 - mix)
        const [alignedA, alignedB] = aligned ?? [slotA.spline, slotB.spline]
        return alignedA.map((point, at) => lerpPoint(point, alignedB[at] ?? point, mix))
      }
      const body: Spline = [now[0], ...pairs.flatMap(pair => points(pair).slice(1))]
      const tail = tailA && tailB ? tailA.slice(1).map((point, index) => lerpPoint(point, tailB[index + 1] ?? point, mix)) : []
      return [...body, ...tail]
    }
    const [first, last] = [padded(0), padded(1)]
    const travel = Math.max(0, ...first.map((point, index) => pointTravel(point, last[index] ?? point)))
    return {
      // Joins made tangent-continuous, as a plain morph's are: a turn that changes hands (a jog to the right becoming one to
      // the left) is otherwise sharp at the moment it flips.
      at: (mix: number) => {
        if (mix <= 0) return a
        return mix >= 1 ? b : smoothJoins(padded(mix))
      },
      travel,
    }
  })
}
