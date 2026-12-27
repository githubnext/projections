/*
 * A link on the same sides in two stages whose waypoints differ: a card moved,
 * so the link crosses other ranks, or the same ranks somewhere else. Rather
 * than fade out on one drawing and in on the other (absent mid-move, though
 * the link itself never changed), the frame morphs one drawing into the
 * other: a crossing both stages have moves with the cards, and a crossing
 * only one has grows out of the end of the link it is nearest (or shrinks
 * back into it), so the frame at either stage draws exactly that stage. A
 * morph is only used when every frame of it keeps the link clear of the
 * cards (the kit's `morphStaysClear`, see `link-clearance.ts`); otherwise the
 * link fades as before. The padding and growing are the kit's
 * (`padded-morph.ts`); what is this renderer's own is what a piece is (a
 * crossing of a rank between two columns of tables) and how the crossings of
 * two drawings line up (`alignment`).
 */
import {
  arrowHeadReach,
  briefHeldShift,
  grownPoint,
  isGrown,
  lerpPoint,
  padSlots,
  routeRadius,
  type MorphSlot,
} from '@githubnext/projections-renderer-kit'
import {lerp} from './fading.js'
import type {FrameLink} from './frame.js'
import type {LinkShape} from './links.js'
import type {SchemaLayoutMode, SchemaPoint} from './schema.js'
import {growingBendRoom, growingStub, growingStubParts, selfLoop} from './constants.js'

/** One rank a link crosses: where it enters the rank and where it leaves it, in the order it travels. */
type Crossing = readonly [SchemaPoint, SchemaPoint]
/** A crossing in one stage of a morph: its own, or one only the other stage has, at the dependent's end or the principal's. */
type Slot = MorphSlot<Crossing>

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
  return slot === undefined || isGrown(slot) ? undefined : slot
}
/** The direction a link between facing sides travels: out of its dependent's side. */
const axisOf = (sides: FrameLink['sides']) => (sides[0] === 'left' ? -1 : 1)
/** Where a link's straight lead-in into its principal begins. */
const finishOf = (end: SchemaPoint, axis: number): SchemaPoint => ({x: end.x - axis * arrowHeadReach, y: end.y})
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
    slots: padSlots(crossings, missing.head, missing.tail),
    tracks: [...zeros(missing.head), ...tracks, ...zeros(missing.tail)],
  })
  const first = fromShorter ? pad(a, from.tracks) : {slots: a, tracks: from.tracks}
  const second = fromShorter ? {slots: b, tracks: to.tracks} : pad(b, to.tracks)
  return {from, to, slots: [first.slots, second.slots], tracks: [first.tracks, second.tracks]}
}

/** Whether S number `run` (from the link's start, `slots.length + 1` of them) grows out of an end in this morph. */
const grows = (morph: LinkMorph, run: number) => morph.slots.some(slots => slots[run] === 'head' || (run > 0 && slots[run - 1] === 'tail'))

/** A growing S in a stage that has every crossing: its room along the axis, and how far it shifts across. */
interface GrownRun {
  room: number
  across: number
}

/** Each S's room along the axis and shift across in a stage that has every crossing (`own`), where the other lacks some. */
function grownRuns(morph: LinkMorph, shape: LinkShape, own: readonly Slot[]): GrownRun[] {
  const axis = axisOf(shape.sides)
  const finish = finishOf(shape.end, axis)
  const runs: GrownRun[] = []
  for (let run = 0; run <= own.length; run++) {
    if (!grows(morph, run)) continue
    const leave = run === 0 ? shape.start : crossingAt(own, run - 1)?.[1]
    const enter = run === own.length ? finish : crossingAt(own, run)?.[0]
    if (leave && enter) runs.push({room: (enter.x - leave.x) * axis, across: Math.abs(enter.y - leave.y)})
  }
  return runs
}

/** The room an S `along` long has for its bends: less the stub it keeps at its start (as the kit's `sTurn`). */
const bendRoom = (along: number) => along - Math.min(growingStub, along / growingStubParts)

/**
 * The most a growing S shifts across in `room` along the axis, on its way to shifting `across` in `full`: what its
 * bends of the kit's one radius make there (`briefHeldShift`) until the room holds two full turns, then on from those
 * two turns' shift in proportion to the room it has gained since, so it reaches `across` at full room. Rising with
 * the room alone, it never steps: a cap lifted at once where the room first holds two turns would let the S jump to
 * its proportional shift in one frame.
 */
function heldShift(room: number, full: number, across: number): number {
  const brief = briefHeldShift(room)
  const turns = 2 * routeRadius
  if (Number.isFinite(brief) || across <= turns || full <= turns) return brief
  return turns + ((across - turns) * Math.min(room - turns, full - turns)) / (full - turns)
}

/**
 * How far crossings growing out of an end have moved across, as a share of their full offset, when they are `share`
 * of the way out along the axis: not at all until each S growing with them has room to bend, so none is ever drawn
 * in less room than an S needs, then in proportion to that room, and never further than each S's bends of the kit's
 * one radius make in the room it has yet (`heldShift`), so a growing S is drawn with standard bends throughout.
 */
function rise(share: number, runs: readonly GrownRun[]): number {
  const room = Math.min(...runs.map(run => run.room))
  const proportional =
    !runs.length || room <= growingBendRoom ? share : Math.max(0, Math.min(1, (share * room - growingBendRoom) / (room - growingBendRoom)))
  // Each S's shift so far over the shift it makes at full room: at most 1, so the S grown out reaches its own drawing.
  const held = runs.map(({room: full, across}) => {
    const most = bendRoom(full)
    return across > 0 ? heldShift(bendRoom(share * full), most, across) / Math.min(across, heldShift(most, most, across)) : Infinity
  })
  return Math.min(proportional, ...held)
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
export function blendAt(morph: LinkMorph, mix: number, start: SchemaPoint, end: SchemaPoint) {
  const {from, to, slots} = morph
  const axis = axisOf(from.sides)
  const anchor = {head: start, tail: finishOf(end, axis)}
  const anchorOf = (shape: LinkShape) => ({head: shape.start, tail: finishOf(shape.end, axis)})
  const lift = [rise(1 - mix, grownRuns(morph, from, slots[0])), rise(mix, grownRuns(morph, to, slots[1]))] as const
  // A crossing only one stage has keeps its offset from the end it grows out of, scaled by how far out it is.
  const grown = (crossing: Crossing, side: 'head' | 'tail', shape: LinkShape, share: number, raised: number) =>
    crossing.map(point => grownPoint(point, anchorOf(shape)[side], anchor[side], {x: share, y: raised}))
  const route = slots[0].flatMap((a, index) => {
    const b = slots[1][index]
    if (isGrown(a)) return b !== undefined && !isGrown(b) ? grown(b, a, to, mix, lift[1]) : []
    if (b !== undefined && isGrown(b)) return grown(a, b, from, 1 - mix, lift[0])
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
