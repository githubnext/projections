/*
 * A link on the same sides in two stages whose waypoints differ: a card moved,
 * so the link crosses other ranks, or the same ranks somewhere else. Rather
 * than fade out on one drawing and in on the other (absent mid-move, though
 * the link itself never changed), the frame morphs one drawing into the
 * other: a crossing both stages have moves with the cards, and a crossing
 * only one has grows out of the end of the link it is nearest (or shrinks
 * back into it), so the frame at either stage draws exactly that stage. A
 * morph is only used when every frame of it keeps the link clear of the
 * cards (`morphStaysClear`); otherwise the link fades as before.
 */
import {arrowHeadReach, sampleSpline} from '@githubnext/projections-renderer-kit'
import {lerp, lerpBox} from './fading.js'
import type {FrameLink} from './frame.js'
import {linkRoute} from './link-geometry.js'
import type {LinkShape} from './links.js'
import type {SchemaBox, SchemaLayout, SchemaLayoutMode, SchemaPoint} from './schema.js'
import {growingBendRoom, morphClearance, morphSamples, morphStep, selfLoop} from './constants.js'

/** One rank a link crosses: where it enters the rank and where it leaves it, in the order it travels. */
type Crossing = readonly [SchemaPoint, SchemaPoint]
/** A crossing in one stage of a morph: its own, or one only the other stage has, at the dependent's end or the principal's. */
type Slot = Crossing | 'head' | 'tail'

/** How a link's drawing in one stage becomes its drawing in the next. */
export interface LinkMorph {
  from: LinkShape
  to: LinkShape
  /** Each stage's crossings, padded to one count with the crossings only the other stage has. */
  slots: readonly [readonly Slot[], readonly Slot[]]
  /** Each stage's S tracks, padded the same way: an S growing out of an end takes no track. */
  tracks: readonly [readonly number[], readonly number[]]
}

function crossingsOf(route: readonly SchemaPoint[]): Crossing[] {
  const crossings: Crossing[] = []
  for (let index = 0; index + 1 < route.length; index += 2) {
    const [enter, leave] = [route[index], route[index + 1]]
    if (enter && leave) crossings.push([enter, leave])
  }
  return crossings
}
/** The crossing in a slot, if the stage has it. */
const crossingAt = (slots: readonly Slot[], index: number): Crossing | undefined => {
  const slot = slots[index]
  return typeof slot === 'string' ? undefined : slot
}
/** The direction a link between facing sides travels: out of its dependent's side. */
const axisOf = (sides: FrameLink['sides']) => (sides[0] === 'left' ? -1 : 1)
/** Where a link's straight lead-in into its principal begins. */
const finishOf = (end: SchemaPoint, axis: number): SchemaPoint => ({x: end.x - axis * arrowHeadReach, y: end.y})
const lerpPoint = (a: SchemaPoint, b: SchemaPoint, mix: number): SchemaPoint => ({x: lerp(a.x, b.x, mix), y: lerp(a.y, b.y, mix)})
/** The rank a crossing crosses, by its column's left edge. */
const columnOf = (crossing: Crossing) => Math.round(Math.min(crossing[0].x, crossing[1].x))
const zeros = (count: number) => Array.from({length: count}, () => 0)

/**
 * Where the crossings only the longer route has sit among the shorter's: before them (at the dependent's end) and
 * after them (at the principal's). The shorter's crossings must be one run of the longer's ranks, in order; a route
 * crossing nothing takes each of the other's crossings at the end of the link it is nearer. Undefined when neither
 * fits, as when both routes have crossings the other lacks at one end.
 */
function alignment(short: readonly Crossing[], long: readonly Crossing[], shape: LinkShape): {head: number; tail: number} | undefined {
  if (!short.length) {
    const finish = finishOf(shape.end, axisOf(shape.sides))
    const nearStart = long.map(([enter, leave]) => {
      const middle = (enter.x + leave.x) / 2
      return Math.abs(middle - shape.start.x) <= Math.abs(middle - finish.x)
    })
    const first = nearStart.indexOf(false)
    const head = first < 0 ? long.length : first
    if (nearStart.slice(head).some(Boolean)) return undefined
    return {head, tail: long.length - head}
  }
  const ranks = long.map(columnOf),
    wanted = short.map(columnOf)
  const head = ranks.indexOf(wanted[0] ?? Number.NaN)
  if (head < 0 || wanted.some((rank, index) => ranks[head + index] !== rank)) return undefined
  return {head, tail: long.length - head - short.length}
}

/** The morph from `from`'s drawing of a link to `to`'s, or undefined when they can't be morphed: another layout or side. */
export function linkMorph(from: LinkShape, to: LinkShape): LinkMorph | undefined {
  if (from.mode !== to.mode || from.sides[0] !== to.sides[0] || from.sides[1] !== to.sides[1]) return undefined
  const a = crossingsOf(from.route),
    b = crossingsOf(to.route)
  if (a.length === b.length) return {from, to, slots: [a, b], tracks: [from.tracks, to.tracks]}
  // Only an S between facing sides crosses ranks; a lane or a loop back to the same side has one fixed shape.
  if (from.mode !== 'columns' || from.sides[0] === from.sides[1]) return undefined
  const fromShorter = a.length < b.length
  const missing = fromShorter ? alignment(a, b, from) : alignment(b, a, to)
  if (!missing) return undefined
  const pad = (crossings: readonly Crossing[], tracks: readonly number[]) => ({
    slots: [
      ...Array.from({length: missing.head}, () => 'head' as const),
      ...crossings,
      ...Array.from({length: missing.tail}, () => 'tail' as const),
    ],
    tracks: [...zeros(missing.head), ...tracks, ...zeros(missing.tail)],
  })
  const first = fromShorter ? pad(a, from.tracks) : {slots: a, tracks: from.tracks}
  const second = fromShorter ? {slots: b, tracks: to.tracks} : pad(b, to.tracks)
  return {from, to, slots: [first.slots, second.slots], tracks: [first.tracks, second.tracks]}
}

/** Whether S number `run` (from the link's start, `slots.length + 1` of them) grows out of an end in this morph. */
const grows = (morph: LinkMorph, run: number) => morph.slots.some(slots => slots[run] === 'head' || (run > 0 && slots[run - 1] === 'tail'))

/** Each S's room along the axis in a stage that has every crossing (`own`), where the other stage lacks some. */
function grownRooms(morph: LinkMorph, shape: LinkShape, own: readonly Slot[]): number[] {
  const axis = axisOf(shape.sides)
  const finish = finishOf(shape.end, axis)
  const rooms: number[] = []
  for (let run = 0; run <= own.length; run++) {
    if (!grows(morph, run)) continue
    const leave = run === 0 ? shape.start : crossingAt(own, run - 1)?.[1]
    const enter = run === own.length ? finish : crossingAt(own, run)?.[0]
    if (leave && enter) rooms.push((enter.x - leave.x) * axis)
  }
  return rooms
}

/**
 * How far crossings growing out of an end have moved across, as a share of their full offset, when they are `share`
 * of the way out along the axis: not at all until each S growing with them has room to bend, so none is ever drawn
 * in less room than an S needs, then in proportion to that room.
 */
function rise(share: number, rooms: readonly number[]): number {
  const room = Math.min(...rooms)
  if (!rooms.length || room <= growingBendRoom) return share
  return Math.max(0, Math.min(1, (share * room - growingBendRoom) / (room - growingBendRoom)))
}

const noRuns: ReadonlySet<number> = new Set()

/** The stage a morph is at when `mix` is at either end of its move, else undefined. */
function endpointShape(morph: LinkMorph, mix: number): LinkShape | undefined {
  if (mix <= 0) return morph.from
  return mix >= 1 ? morph.to : undefined
}

/**
 * A morph's waypoints and tracks `mix` of the way from one stage to the next, between the frame's own `start` and
 * `end` (its ports, where its cards are now), and which of its S's grow out of an end (they bend only once they have
 * room, so they need no turn room of their own).
 */
export function morphAt(morph: LinkMorph, mix: number, start: SchemaPoint, end: SchemaPoint) {
  // At either end of the move, exactly that stage's own drawing: no crossing collapsed onto an end.
  const settled = endpointShape(morph, mix)
  if (settled) return {route: settled.route, tracks: settled.tracks, growing: noRuns}
  return blendAt(morph, mix, start, end)
}

/** The morph's padded drawing at `mix`: one point pair for every slot, a crossing a stage lacks collapsed onto its end. */
function blendAt(morph: LinkMorph, mix: number, start: SchemaPoint, end: SchemaPoint) {
  const {from, to, slots} = morph
  const axis = axisOf(from.sides)
  const anchor = {head: start, tail: finishOf(end, axis)}
  const anchorOf = (shape: LinkShape) => ({head: shape.start, tail: finishOf(shape.end, axis)})
  const lift = [rise(1 - mix, grownRooms(morph, from, slots[0])), rise(mix, grownRooms(morph, to, slots[1]))] as const
  // A crossing only one stage has keeps its offset from the end it grows out of, scaled by how far out it is.
  const grown = (crossing: Crossing, side: 'head' | 'tail', shape: LinkShape, share: number, raised: number) =>
    crossing.map(point => ({
      x: anchor[side].x + (point.x - anchorOf(shape)[side].x) * share,
      y: anchor[side].y + (point.y - anchorOf(shape)[side].y) * raised,
    }))
  const route = slots[0].flatMap((a, index) => {
    const b = slots[1][index]
    if (typeof a === 'string') return typeof b === 'object' ? grown(b, a, to, mix, lift[1]) : []
    if (typeof b === 'string') return grown(a, b, from, 1 - mix, lift[0])
    return b ? [lerpPoint(a[0], b[0], mix), lerpPoint(a[1], b[1], mix)] : []
  })
  const [ta, tb] = morph.tracks
  const tracks = Array.from({length: Math.max(ta.length, tb.length)}, (_, index) => lerp(ta[index] ?? 0, tb[index] ?? 0, mix))
  const growing = new Set(Array.from({length: slots[0].length + 1}, (_, run) => run).filter(run => grows(morph, run)))
  return {route, tracks, growing}
}

/**
 * The waypoints a link is drawn through between its ports `start` and `end`: a self link in columns loops out from
 * its card's side by a fixed distance wherever the card is, and a gutter lane runs between its rows; any other link
 * takes its route.
 */
export function drawnRoute(route: readonly SchemaPoint[], mode: SchemaLayoutMode, self: boolean, start: SchemaPoint, end: SchemaPoint) {
  if (self && mode === 'columns') {
    return [
      {x: start.x + selfLoop, y: start.y},
      {x: start.x + selfLoop, y: end.y},
    ]
  }
  const lane = route[0]
  if (mode === 'stack' && lane && route.length === 2) {
    return [
      {x: lane.x, y: start.y},
      {x: lane.x, y: end.y},
    ]
  }
  return [...route]
}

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
