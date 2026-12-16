// Whether a morph (see `link-morph.ts`) keeps its link clear of the cards in every frame of its move.
import {sampleSpline} from '@githubnext/projections-renderer-kit'
import {lerpBox} from './fading.js'
import {linkRoute} from './link-geometry.js'
import {blendAt, drawnRoute, lerpPoint, morphAt, type LinkMorph} from './link-morph.js'
import type {SchemaBox, SchemaLayout, SchemaPoint} from './schema.js'
import {morphClearance, morphSamples, morphStep} from './constants.js'

const inside = (point: SchemaPoint, box: SchemaBox) =>
  point.x > box.x + morphClearance &&
  point.x < box.x + box.width - morphClearance &&
  point.y > box.y + morphClearance &&
  point.y < box.y + box.height - morphClearance

/** How far apart two points are along both axes together: at least as far as the straight distance. */
const travelOf = (a: SchemaPoint, b: SchemaPoint) => Math.abs(b.x - a.x) + Math.abs(b.y - a.y)

/** The box around a spline's points and handles, which holds the whole curve. */
function hullOf(spline: readonly SchemaPoint[]): SchemaBox {
  const xs = spline.map(point => point.x),
    ys = spline.map(point => point.y)
  const [x, y] = [Math.min(...xs), Math.min(...ys)]
  return {x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y}
}

/** Whether two boxes share any interior: a card a route's hull doesn't reach can't hold any of it. */
const overlaps = (a: SchemaBox, b: SchemaBox) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height

/**
 * Whether every frame of a morph keeps the link out of every card both stages lay out (a card only one stage has is
 * hidden while the cards move), its ports where the cards are. Frames are checked evenly through the move, closely
 * enough that no route point or card edge travels more than half the smallest card's smaller side (and never less
 * than `morphStep`) between two checks, so a long move can't carry a crossing past a card unseen; only cards the route's hull reaches are sampled against.
 */
export function morphStaysClear(morph: LinkMorph, layouts: readonly [SchemaLayout, SchemaLayout], self: boolean): boolean {
  const [a, b] = layouts
  const shared = [...a.tables].flatMap(([id, box]) => {
    const other = b.tables.get(id)
    return other ? [[box, other] as const] : []
  })
  const {mode, sides} = morph.from
  const pointsAt = (mix: number) => {
    const start = lerpPoint(morph.from.start, morph.to.start, mix),
      end = lerpPoint(morph.from.end, morph.to.end, mix)
    const {route, tracks} = morphAt(morph, mix, start, end)
    return {points: [start, ...drawnRoute(route, mode, self, start, end), end], tracks}
  }
  // Every point of the padded drawing moves monotonically between its two stages (a lerp, or a growing crossing's
  // clamped rise), so its whole path is no longer than the distance between its two ends along both axes.
  const paddedAt = (mix: number) => {
    const start = lerpPoint(morph.from.start, morph.to.start, mix),
      end = lerpPoint(morph.from.end, morph.to.end, mix)
    return [start, ...drawnRoute(blendAt(morph, mix, start, end).route, mode, self, start, end), end]
  }
  const [first, last] = [paddedAt(0), paddedAt(1)]
  const routeTravel = Math.max(0, ...first.map((point, index) => travelOf(point, last[index] ?? point)))
  const cardTravel = Math.max(
    0,
    ...shared.map(([box, other]) => travelOf(box, other) + Math.abs(other.width - box.width) + Math.abs(other.height - box.height)),
  )
  // No card can slip between two checks that move it, relative to the route, by under half its smaller side.
  const smallest = Math.min(Infinity, ...shared.flatMap(([box, other]) => [box.width, box.height, other.width, other.height]))
  const step = Math.max(morphStep, Number.isFinite(smallest) ? smallest / 2 : morphStep)
  const samples = Math.max(morphSamples, Math.ceil((routeTravel + cardTravel) / step))
  for (let sample = 1; sample < samples; sample++) {
    const mix = sample / samples
    const {points, tracks} = pointsAt(mix)
    const spline = linkRoute({points, sides, tracks, shape: mode === 'stack' || self ? 'orthogonal' : 'curved'})
    const hull = hullOf(spline)
    const near = shared.map(([box, other]) => lerpBox(box, other, mix)).filter(box => overlaps(box, hull))
    if (near.length && sampleSpline(spline).some(point => near.some(box => inside(point, box)))) return false
  }
  return true
}
