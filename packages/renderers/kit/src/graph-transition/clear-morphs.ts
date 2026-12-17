// Routes a move would redraw that a morph matched turn by turn carries clear of the cards instead.
import type {Point} from '../edge-arrows.js'
import type {GraphLayout} from '../layout.js'
import {courseIndex} from '../routes/courses.js'
import {boxTravel, morphStaysClear, type MorphCard} from '../morph-clearance.js'
import type {FaceBox, Spline} from '../splines.js'
import {scrubSamples} from '../constants.js'
import type {RouteMorph} from './geometry.js'
import {directRoute, interpolate, morphRoute, smoothJoins} from './morph.js'
import {morphWiggles} from './quality.js'
import type {Ends} from './timing.js'
import {cornerMorphs} from './corner-morph.js'
import {turnMorphs} from './turn-morph.js'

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
    return [{id, travel: boxTravel(box(0), box(1)), at: (mix: number) => (visible(id, mix) ? box(mix) : undefined)}]
  })
}

/**
 * Of the routes a move from `before` to `after` would redraw (`redraw`, see `crossingMorphs`), those a morph of their
 * corners (`cornerMorphs`) or one matched turn by turn (`turnMorphs`) carries from one layout's route to the other's instead, drawn in full throughout: the
 * first of its ways to line the two routes up that never wiggles more than either end (a turn that changes hands is
 * sharp at the moment it flips, as no continuous morph can avoid, so a join's kink isn't counted) and keeps the route clear of
 * every card drawn while it moves (`visible`, by card and mix; see `morphStaysClear`). A route redrawn because its
 * morph would run along another (`hidden`) is left redrawn. Returns each such route's drawing through the move.
 */
export function clearMorphs(input: {
  before: GraphLayout
  after: GraphLayout
  redraw: ReadonlySet<string>
  hidden: ReadonlySet<string>
  ends: ReadonlyMap<string, Ends>
  visible: (id: string, mix: number) => boolean
  axis: Point
  /** How each route is drawn, by key (see `crossingMorphs`): routes drawn alike may share a course. */
  drawn?: ReadonlyMap<string, string>
}): Map<string, RouteMorph> {
  const {before, after, redraw, hidden, ends, visible, axis, drawn} = input
  const morphs = new Map<string, RouteMorph>()
  const candidates = [...redraw].flatMap(key => {
    const [a, b, edge] = [before.routes.get(key), after.routes.get(key), ends.get(key)]
    return a && b && edge && !hidden.has(key) ? [{key, a, b, edge}] : []
  })
  if (!candidates.length) return morphs
  const cards = movingCards(before, after, visible)
  // As finely as a scrub shows them, as `crossingMorphs` reads a plain morph.
  const fine = Array.from({length: scrubSamples - 1}, (_, index) => (index + 1) / scrubSamples)
  // Every twentieth of the move, as `hiddenMorphs` reads plain morphs: two routes on one course stay on it longer.
  const coarse = fine.filter((_, index) => index % 2 === 1)
  const hides = meetsAnother({before, after, redraw, ends, axis, drawn, morphs, visible}, coarse)
  for (const {key, a, b, edge} of candidates) {
    const around: MorphCard[] = cards.map(card => ({...card, own: card.id === edge.from || card.id === edge.to}))
    const morph = [...cornerMorphs(a, b), ...turnMorphs(a, b)].find(
      candidate =>
        !morphWiggles(a, b, candidate.at, fine, {kinks: false}) &&
        morphStaysClear(candidate.at, candidate.travel, around) &&
        !hides(key, candidate.at),
    )
    if (morph) morphs.set(key, morph.at)
  }
  return morphs
}

/**
 * Whether a route's morph (`route`, by mix) would run, at any of `mixes`, along a route drawn differently that shares a
 * card with it, as `hiddenMorphs` keeps plain morphs from doing: each other route drawn as the move draws it, morphed
 * (one already carried in `morphs`, else its plain morph) or, while it is redrawn and so fading or one of its cards
 * isn't drawn, not at all.
 */
function meetsAnother(
  move: {
    before: GraphLayout
    after: GraphLayout
    redraw: ReadonlySet<string>
    ends: ReadonlyMap<string, Ends>
    axis: Point
    drawn: ReadonlyMap<string, string> | undefined
    morphs: ReadonlyMap<string, RouteMorph>
    visible: (id: string, mix: number) => boolean
  },
  mixes: readonly number[],
): (key: string, route: RouteMorph) => boolean {
  const {before, after, redraw, ends, axis, drawn, morphs, visible} = move
  if (!drawn) return () => false
  const centre = (id: string, mix: number): Point | undefined => {
    const from = before.points.get(id),
      to = after.points.get(id)
    return from && to ? {x: interpolate(from.x, to.x, mix), y: interpolate(from.y, to.y, mix)} : undefined
  }
  const drawnAt = (key: string, mix: number): Spline | undefined => {
    const morph = morphs.get(key)
    const [a, b, edge] = [before.routes.get(key), after.routes.get(key), ends.get(key)]
    if (!edge || !visible(edge.from, mix) || !visible(edge.to, mix)) return undefined
    if (morph) return morph(mix)
    if (!a || !b || redraw.has(key)) return undefined
    const [source, target] = [centre(edge.from, mix), centre(edge.to, mix)]
    const direct = source && target ? directRoute(key, before, after, mix, source, target, axis) : undefined
    return direct ?? smoothJoins(morphRoute(a, b, mix))
  }
  return (key, route) => {
    const edge = ends.get(key)
    if (!edge) return false
    const partners = [...before.routes.keys()].filter(other => {
      const its = ends.get(other)
      return (
        other !== key &&
        its !== undefined &&
        drawn.get(other) !== drawn.get(key) &&
        [its.from, its.to].some(id => id === edge.from || id === edge.to)
      )
    })
    if (!partners.length) return false
    return mixes.some(mix => {
      const index = courseIndex<string>(other => drawn.get(other) ?? '')
      for (const other of partners) {
        const course = drawnAt(other, mix)
        if (course) index.set(other, course)
      }
      index.set(key, route(mix))
      return index.along(key, other => other !== key).length > 0
    })
  }
}
