// Routes a move would redraw that a morph matched turn by turn carries clear of the cards instead.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import {courseIndex} from '../routes/courses.js'
import {boxAround, boxTravel, morphStaysClear, type MorphCard} from '../morph-clearance.js'
import type {FaceBox, Spline} from '../splines.js'
import {followEndpoints} from '../follow-endpoints.js'
import {scrubSamples, VISIBLE} from '../constants.js'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import type {RouteMorph} from './geometry.js'
import {directRoute, interpolate, morphRoute, redrawPresence, smoothJoins} from './morph.js'
import {morphWiggles} from './quality.js'
import type {Ends} from './timing.js'
import {cornerMorphs} from './corner-morph.js'
import {turnMorphs} from './turn-morph.js'
import type {RouteMorphing} from './route-pieces.js'
import {squareRoute} from '../routes/square.js'

/** The cards a move draws (boundaries aside), each where it is `mix` of the way through, or undefined while hidden. */
function movingCards(before: GraphLayout, after: GraphLayout, visible: (id: string, mix: number) => boolean) {
  const ids = new Set([...before.points.keys(), ...after.points.keys()].filter(id => !before.groups.has(id) && !after.groups.has(id)))
  return [...ids].flatMap(id => {
    const [a, b] = [before.points.get(id) ?? after.points.get(id), after.points.get(id) ?? before.points.get(id)]
    const [sizeA, sizeB] = [before.sizes.get(id) ?? after.sizes.get(id), after.sizes.get(id) ?? before.sizes.get(id)]
    if (!a || !b || !sizeA || !sizeB) return []
    const box = (mix: number): FaceBox => {
      const width = interpolate(sizeA.width, sizeB.width, mix),
        height = interpolate(sizeA.height, sizeB.height, mix)
      return {x: interpolate(a.x, b.x, mix) - width / 2, y: interpolate(a.y, b.y, mix) - height / 2, width, height}
    }
    return [{id, travel: boxTravel(box(0), box(1)), swept: boxAround(box(0), box(1)), at: box, shown: (mix: number) => visible(id, mix)}]
  })
}

/**
 * Of the routes a move from `before` to `after` would redraw (`redraw`, see `crossingMorphs`), those a morph of their
 * corners (`cornerMorphs`) or one matched turn by turn (`turnMorphs`) carries from one layout's route to the other's instead, drawn in full throughout: the
 * first of its ways to line the two routes up that never wiggles more than either end (a turn that changes hands is
 * sharp at the moment it flips, as no continuous morph can avoid, so a join's kink isn't counted) and keeps the route clear of
 * every card drawn while it moves (`visible`, by card and mix; see `morphStaysClear`). A route redrawn because its
 * morph would run along another (`hidden`) is left redrawn, as is one not `kept` (rewired, arriving or leaving, or between
 * cards that do), which fades with its own step anyway. Returns each such route's drawing through the move.
 */
export function clearMorphs(input: {
  before: GraphLayout
  after: GraphLayout
  redraw: ReadonlySet<string>
  hidden: ReadonlySet<string>
  /** The routes worth carrying: relationships drawn between the same two cards at both ends of the transition. */
  kept: ReadonlySet<string>
  ends: ReadonlyMap<string, Ends>
  visible: (id: string, mix: number) => boolean
  /** Whether a route (by key) is present at a mix, as its relationship's step fades it (see `frameEdges`). */
  present: (key: string, mix: number) => boolean
  axis: Point
  /** How each route looks, by key: its change and its paint. Routes that look alike may share a course. */
  looks: ReadonlyMap<string, string>
}): Map<string, RouteMorph> {
  const {before, after, redraw, hidden, kept, ends, visible, present, axis, looks} = input
  const morphs = new Map<string, RouteMorph>()
  const candidates = [...redraw].flatMap(key => {
    const [a, b, edge] = [before.routes.get(key), after.routes.get(key), ends.get(key)]
    return a && b && edge && kept.has(key) && !hidden.has(key) ? [{key, a, b, edge}] : []
  })
  if (!candidates.length) return morphs
  const cards = movingCards(before, after, visible)
  // As finely as a scrub shows them, as `crossingMorphs` reads a plain morph.
  const fine = Array.from({length: scrubSamples - 1}, (_, index) => (index + 1) / scrubSamples)
  // Every twentieth of the move, as `hiddenMorphs` reads plain morphs: two routes on one course stay on it longer.
  const coarse = fine.filter((_, index) => index % 2 === 1)
  const hides = meetsAnother(
    {
      before,
      after,
      redraw,
      ends,
      axis,
      looks,
      morphs,
      shown: (key, edge, mix) => present(key, mix) && visible(edge.from, mix) && visible(edge.to, mix),
    },
    coarse,
  )
  for (const {key, a, b, edge} of candidates) {
    const around: MorphCard[] = cards.map(card => ({...card, own: card.id === edge.from || card.id === edge.to}))
    // A square route matched turn by turn is carried only where every frame of it stays square (`squareRoute`).
    const square = squareRoute(a) !== undefined || squareRoute(b) !== undefined
    const keepsSquare = (candidate: RouteMorphing) => !square || coarse.every(mix => squareRoute(candidate.at(mix)) !== undefined)
    const morph = [...cornerMorphs(a, b), ...turnMorphs(a, b).filter(keepsSquare)].find(
      // Cheapest first: most candidates that fail pass through a card.
      candidate =>
        morphStaysClear(candidate.at, candidate.travel, around) &&
        !morphWiggles(a, b, candidate.at, fine, {kinks: false}) &&
        !hides(key, candidate.at),
    )
    if (morph) morphs.set(key, morph.at)
  }
  return morphs
}

/**
 * Whether a route's morph (`route`, by mix) would run, at any of `mixes`, along a route that looks different and shares a
 * card with it, as `hiddenMorphs` keeps plain morphs from doing. Every other route is read as the frame draws it
 * (`frameEdges`), while it is shown (`shown`): morphed (one already carried in `morphs`, else its plain morph), or
 * keeping one layout's course with its cards (redrawn, fading out on the first and in on the second, or in one layout
 * only, arriving or leaving).
 */
function meetsAnother(
  move: {
    before: GraphLayout
    after: GraphLayout
    redraw: ReadonlySet<string>
    ends: ReadonlyMap<string, Ends>
    axis: Point
    looks: ReadonlyMap<string, string>
    morphs: ReadonlyMap<string, RouteMorph>
    shown: (key: string, edge: Ends, mix: number) => boolean
  },
  mixes: readonly number[],
): (key: string, route: RouteMorph) => boolean {
  const {before, after, redraw, ends, axis, looks, morphs, shown} = move
  const centre = (id: string, mix: number): Point | undefined => {
    const from = before.points.get(id) ?? after.points.get(id),
      to = after.points.get(id) ?? from
    return from && to ? {x: interpolate(from.x, to.x, mix), y: interpolate(from.y, to.y, mix)} : undefined
  }
  // One layout's route kept between its cards where they are now: the same S, or that route dragged with them.
  const held = (key: string, layout: GraphLayout, edge: Ends, mix: number): Spline | undefined => {
    const [route, source, target] = [layout.routes.get(key), centre(edge.from, mix), centre(edge.to, mix)]
    const [from, to] = [layout.points.get(edge.from), layout.points.get(edge.to)]
    if (!route || !source || !target || !from || !to) return undefined
    const direct = directRoute(key, layout, layout, 0, source, target, axis)
    const offset = (now: Point, then: Point) => ({x: now.x - then.x, y: now.y - then.y})
    return direct ?? smoothJoins(followEndpoints(route, offset(source, from), offset(target, to)))
  }
  const drawnAt = (key: string, mix: number): Spline | undefined => {
    const edge = ends.get(key)
    if (!edge || !shown(key, edge, mix)) return undefined
    const morph = morphs.get(key)
    if (morph) return morph(mix)
    const [a, b] = [before.routes.get(key), after.routes.get(key)]
    if (a && b && redraw.has(key)) return redrawPresence(mix) > VISIBLE ? held(key, showsAfter(mix) ? after : before, edge, mix) : undefined
    if (!a || !b) return held(key, a ? before : after, edge, mix)
    const [source, target] = [centre(edge.from, mix), centre(edge.to, mix)]
    const direct = source && target ? directRoute(key, before, after, mix, source, target, axis) : undefined
    return direct ?? smoothJoins(morphRoute(a, b, mix))
  }
  const keys = [...new Set([...before.routes.keys(), ...after.routes.keys()])]
  return (key, route) => {
    const edge = ends.get(key)
    if (!edge) return false
    const partners = keys.filter(other => {
      const its = ends.get(other)
      return (
        other !== key &&
        its !== undefined &&
        looks.get(other) !== looks.get(key) &&
        [its.from, its.to].some(id => id === edge.from || id === edge.to)
      )
    })
    if (!partners.length) return false
    return mixes.some(mix => {
      const index = courseIndex<string>(other => looks.get(other) ?? '')
      for (const other of partners) {
        const course = drawnAt(other, mix)
        if (course) index.set(other, course)
      }
      index.set(key, route(mix))
      return index.along(key, other => other !== key).length > 0
    })
  }
}
