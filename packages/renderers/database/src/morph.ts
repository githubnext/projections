import {lerp, lerpBox, smooth} from './fading.js'
import {morphGroups} from './group-frames.js'
import type {FrameColumn, FrameLink, FrameTable, FrameTag, SchemaFrame} from './frame.js'
import {sideX, type LinkShape} from './links.js'
import {linkMorph, morphAt, type LinkMorph} from './link-morph.js'
import {handOverMorph} from './link-hand-over.js'
import {linkMorphStaysClear} from './link-clearance.js'
import type {SchemaBox, SchemaPoint} from './schema.js'
import {morphFadeMs, moveEasePower, moveMs, pixelTolerance} from './constants.js'
import {compareIds} from '@githubnext/projections-renderer-kit'

/**
 * Where a move between two frames is (`morphSchemaFrame`), in three phases that never overlap: what only the old frame
 * draws fades out where it is (`leave`, 1 to 0), then what both draw moves (`move`, 0 to 1), then what only the new
 * frame draws fades in where it goes (`arrive`, 0 to 1). So nothing that arrives or leaves is ever drawn where a moving
 * card or box passes, and a box appears only once the space it takes is clear. A phase nothing needs takes no time.
 */
export interface MorphPhase {
  leave: number
  move: number
  arrive: number
}

/** The IDs of what a frame draws: its cards, their rows, its links, tags and namespace boxes. */
function drawnIds(frame: SchemaFrame): Set<string> {
  return new Set([
    ...frame.tables.flatMap(table => [`card ${table.change.id}`, ...table.columns.map(row => `row ${row.change.id}`)]),
    ...frame.links.map(link => `link ${link.relationship}`),
    ...frame.tags.map(tag => `tag ${tag.change.id}`),
    ...(frame.groups ?? []).map(group => `group ${group.name}`),
  ])
}

/** Where `f`, linear from `f0` at 0 to `f1` at 1, is above 0 within [0, 1]: `[from, to]`, empty when `from >= to`. */
function positiveSpan(f0: number, f1: number): [number, number] {
  const slope = f1 - f0
  if (slope === 0) return f0 > 0 ? [0, 1] : [1, 0]
  const root = -f0 / slope
  if (slope > 0) return [Math.max(0, root), 1]
  else return [0, Math.min(1, root)]
}

/**
 * Whether two boxes, each moving in a straight line from its first place to its second (`lerpBox`), overlap by more
 * than a hair at any point of their moves: each edge's clearance is linear in the move, so the moves overlap where all
 * four are positive at once, an interval found exactly rather than at samples a fast card could pass between.
 */
function movesOverlap(a: [SchemaBox, SchemaBox], b: [SchemaBox, SchemaBox]): boolean {
  const clearances = (one: SchemaBox, other: SchemaBox) => [
    other.x + other.width - pixelTolerance - one.x,
    one.x + one.width - pixelTolerance - other.x,
    other.y + other.height - pixelTolerance - one.y,
    one.y + one.height - pixelTolerance - other.y,
  ]
  const [start, end] = [clearances(a[0], b[0]), clearances(a[1], b[1])]
  const spans = start.map((value, index) => positiveSpan(value, end[index] ?? value))
  const from = Math.max(...spans.map(span => span[0]))
  const to = Math.min(...spans.map(span => span[1]))
  return from < to
}

/**
 * Cards both frames draw whose moves would cross another's: a narrower scope can order a namespace's cards otherwise (its
 * keys aren't all there), and two cards swapping places would pass through each other. Each such card jumps, as a row
 * that changes order does: it fades out where it was before anything moves, and in where it goes once all have moved.
 * Of two that would cross, the one that crosses most others jumps, else the one that moves farther, else the later ID.
 */
function crossingCards(from: SchemaFrame, to: SchemaFrame): Set<string> {
  const before = new Map(from.tables.map(table => [table.change.id, table.box]))
  const moving = to.tables.flatMap(table => {
    const was = before.get(table.change.id)
    return was ? [{id: table.change.id, was, box: table.box, distance: Math.hypot(table.box.x - was.x, table.box.y - was.y)}] : []
  })
  const cross = (one: (typeof moving)[number], other: (typeof moving)[number]) => movesOverlap([one.was, one.box], [other.was, other.box])
  let open = moving.flatMap((one, index) => moving.slice(index + 1).flatMap(other => (cross(one, other) ? [[one, other]] : [])))
  const jumpers = new Set<string>()
  while (open.length) {
    const count = new Map<string, number>()
    for (const pair of open) for (const card of pair) count.set(card.id, (count.get(card.id) ?? 0) + 1)
    const crossings = (card: (typeof moving)[number]) => count.get(card.id) ?? 0
    const [jumper] = open.flat().toSorted((a, b) => crossings(b) - crossings(a) || b.distance - a.distance || compareIds(b.id, a.id))
    if (!jumper) break
    jumpers.add(jumper.id)
    open = open.filter(pair => !pair.includes(jumper))
  }
  return jumpers
}

/** Whether a link is drawn the same way in two frames: the same shape, waypoints and sides, so its waypoints can move. */
function drawnAlike(was: FrameLink, link: FrameLink): boolean {
  return (
    was.shape === link.shape && was.points.length === link.points.length && was.sides[0] === link.sides[0] && was.sides[1] === link.sides[1]
  )
}

/**
 * Each link `to` draws and the one `from` drew for it: by its key, else the same relationship drawn another way
 * (between rows in one layout and between the tables' headers in the other, as when its column folds).
 */
function linkPairs(from: SchemaFrame, to: SchemaFrame): Map<string, FrameLink> {
  const keys = new Set(to.links.map(link => link.key))
  const unmatched = from.links.filter(link => !keys.has(link.key))
  const byKey = new Map(from.links.map(link => [link.key, link]))
  const previous = new Map<string, FrameLink>()
  const taken = new Set<string>()
  for (const link of to.links) {
    const was = byKey.get(link.key) ?? unmatched.find(item => item.relationship === link.relationship && !taken.has(item.key))
    if (!was) continue
    previous.set(link.key, was)
    taken.add(was.key)
  }
  return previous
}

/**
 * What a move between two frames needs, worked out once per pair of frames: the cards that jump, each link and the one
 * it was, the links whose route changes and how each morphs (`morphs`, by key), the links drawn another way in each
 * frame that can't morph (`redrawn`), and each phase's length.
 */
interface MorphPlan {
  jumpers: Set<string>
  previous: Map<string, FrameLink>
  morphs: Map<string, LinkMorph>
  redrawn: Set<string>
  phases: {leave: number; move: number; arrive: number}
}

const plans = new WeakMap<SchemaFrame, WeakMap<SchemaFrame, MorphPlan>>()

/** A frame's drawing of a link as the link morph reads one (`linkMorph`): its route between its ends, on its sides. */
function shapeOf(link: FrameLink, mode: SchemaFrame['mode']): LinkShape {
  const start = link.points[0] ?? {x: 0, y: 0}
  return {
    mode,
    sides: link.sides,
    route: link.points.slice(1, -1),
    tracks: link.tracks,
    ports: {from: 0, to: 0},
    start,
    end: link.points.at(-1) ?? start,
    signature: '',
  }
}

/**
 * The move from `from` to `to` (`MorphPlan`): a fade only when something leaves or arrives, a card jumps or a link is
 * redrawn. A link routed another way in each frame on the same sides morphs from one route into the other as a step's
 * does (`linkMorph`): crossings both have move with the cards and one only one has grows out of an end, so it stays
 * drawn, attached to its rows, throughout. Routes that cross ranks the other doesn't at both ends hand over: the old
 * one's crossings shrink into the dependent's end as the new one's grow out of the principal's (`handOverMorph`). Carrying either route to where the cards are mid-move would stray far from
 * both its ends, its waypoints routed round the cards where the other frame places them. One that can't morph (it
 * leaves another side, the layout changes mode, or a frame of the morph would cross a moving card) is redrawn, as a step
 * redraws one: it fades out on its old route before the cards move and in on its new one once they have.
 */
function morphPlan(from: SchemaFrame, to: SchemaFrame): MorphPlan {
  const known = plans.get(from) ?? new WeakMap<SchemaFrame, MorphPlan>()
  plans.set(from, known)
  const found = known.get(to)
  if (found) return found
  const [was, now] = [drawnIds(from), drawnIds(to)]
  const jumpers = crossingCards(from, to)
  const previous = linkPairs(from, to)
  const morphs = new Map<string, LinkMorph>()
  const redrawn = new Set<string>()
  // The cards that move from one frame's place to the other's: a morph keeps clear of them throughout, as a step's does
  // (`linkMorphStaysClear`), else the link is redrawn. A card that jumps fades rather than moving through the others.
  const placesOf = (frame: SchemaFrame) =>
    new Map(frame.tables.filter(table => !jumpers.has(table.change.id)).map(table => [table.change.id, table.box]))
  const moving = [{tables: placesOf(from)}, {tables: placesOf(to)}] as const
  for (const link of to.links) {
    const before = previous.get(link.key)
    if (!before || drawnAlike(before, link)) continue
    const [old, fresh] = [shapeOf(before, from.mode), shapeOf(link, to.mode)]
    const morph = linkMorph(old, fresh) ?? handOverMorph(old, fresh)
    const ends = [link.dependent, link.principal]
    if (morph && linkMorphStaysClear(morph, moving, link.dependent === link.principal, ends)) morphs.set(link.key, morph)
    else redrawn.add(link.key)
  }
  const fades = jumpers.size > 0 || redrawn.size > 0
  const leaves = fades || [...was].some(id => !now.has(id))
  const arrives = fades || [...now].some(id => !was.has(id))
  const plan = {
    jumpers,
    previous,
    morphs,
    redrawn,
    phases: {leave: leaves ? morphFadeMs : 0, move: moveMs, arrive: arrives ? morphFadeMs : 0},
  }
  known.set(to, plan)
  return plan
}

/** How long each phase of a move from `from` to `to` takes, in milliseconds (`morphPlan`). */
export function morphPhases(from: SchemaFrame, to: SchemaFrame): {leave: number; move: number; arrive: number} {
  return morphPlan(from, to).phases
}

/** How long a move from `from` to `to` takes, in milliseconds (`morphPhases`). */
export function morphMs(from: SchemaFrame, to: SchemaFrame): number {
  const phases = morphPhases(from, to)
  return phases.leave + phases.move + phases.arrive
}

/** The phases at `mix`, the share of the move's time gone (0 to 1): fades smoothed, the move eased out. */
export function morphPhase(from: SchemaFrame, to: SchemaFrame, mix: number): MorphPhase {
  const phases = morphPhases(from, to)
  const now = mix * (phases.leave + phases.move + phases.arrive)
  const share = (start: number, length: number) => (length > 0 ? Math.max(0, Math.min(1, (now - start) / length)) : 1)
  const moved = share(phases.leave, phases.move)
  return {
    leave: 1 - smooth(share(0, phases.leave)),
    move: 1 - (1 - moved) ** moveEasePower,
    arrive: smooth(share(phases.leave + phases.move, phases.arrive)),
  }
}

const lerpPoint = (a: SchemaPoint, b: SchemaPoint, mix: number): SchemaPoint => ({x: lerp(a.x, b.x, mix), y: lerp(a.y, b.y, mix)})

/** Each card's box and its rows' tops: where a link's ends are attached. */
type Places = Map<string, {box: SchemaBox; tops: Map<string, number>}>

function places(tables: readonly FrameTable[]): Places {
  return new Map(
    tables.map(table => [table.change.id, {box: table.box, tops: new Map(table.columns.map(row => [row.change.id, row.top]))}]),
  )
}

/**
 * A card's rows between two layouts: rows both have move, and rows only one has fade. One arriving is never more present
 * than the card has room for it; one leaving fades out where it was, as the card closes, rather than going at once as
 * the card's edge passes it (an edge can cross a whole row in a frame).
 */
function morphColumns(from: readonly FrameColumn[], to: readonly FrameColumn[], phase: MorphPhase, height: number): FrameColumn[] {
  const before = new Map(from.map(row => [row.change.id, row]))
  const after = new Set(to.map(row => row.change.id))
  const room = (row: FrameColumn) => Math.max(0, Math.min(1, (height - row.top) / row.height))
  return [
    ...to.map(row => {
      const old = before.get(row.change.id)
      if (!old) return {...row, opacity: row.opacity * phase.arrive * room(row)}
      return {
        ...row,
        top: lerp(old.top, row.top, phase.move),
        height: lerp(old.height, row.height, phase.move),
        opacity: lerp(old.opacity, row.opacity, phase.move),
      }
    }),
    ...from.filter(row => !after.has(row.change.id)).map(row => ({...row, opacity: row.opacity * phase.leave})),
  ]
}

/**
 * A card's box while it moves (`box`, from `was`), kept tall enough for the rows only its old layout has (`from`, not
 * in `to`) as they fade out: its edge, which clips what it holds, follows them in as they go, rather than cutting a row
 * still drawn.
 */
function closing(box: SchemaBox, was: SchemaBox, from: readonly FrameColumn[], to: readonly FrameColumn[], leave: number): SchemaBox {
  const kept = new Set(to.map(row => row.change.id))
  const leavingRows = from.filter(row => !kept.has(row.change.id) && row.opacity > 0)
  // No taller than the card was drawn as the move starts: a move that starts mid-move holds what was still drawn.
  const foot = Math.min(was.height, Math.max(0, ...leavingRows.map(row => row.top + row.height)))
  return foot > box.height ? {...box, height: box.height + (foot - box.height) * leave} : box
}

/** A card that jumps (`crossingCards`): where it was as it fades out, then where it goes as it fades in. */
function jumped(old: FrameTable, table: FrameTable, phase: MorphPhase): FrameTable {
  if (phase.arrive > 0) return {...table, opacity: table.opacity * phase.arrive}
  return {...old, opacity: old.opacity * phase.leave}
}

/** Tags between two frames: those both draw blend, those only one draws fade in or out in their slots. */
function morphTags(from: readonly FrameTag[], to: readonly FrameTag[], phase: MorphPhase): FrameTag[] {
  const before = new Map(from.map(tag => [tag.change.id, tag]))
  const after = new Set(to.map(tag => tag.change.id))
  return [
    ...to.map(tag => {
      const old = before.get(tag.change.id)
      return {...tag, opacity: old ? lerp(old.opacity, tag.opacity, phase.move) : tag.opacity * phase.arrive}
    }),
    ...from.filter(tag => !after.has(tag.change.id)).map(tag => ({...tag, opacity: tag.opacity * phase.leave})),
  ]
}

/**
 * A schema frame between two layouts of it (before and after a change of scope or a fold opening): cards and rows move
 * from their old places to their new ones, and every link drawn alike in both stays attached to the rows it joins while
 * they move. Only what one layout has fades: a card, row, link, tag or namespace box the change adds or removes, out
 * before the rest moves and in after (`morphPhase`). A link routed another way in each morphs from one route into the
 * other, and one that can't is redrawn (`morphPlan`), so no route is drawn against cards it wasn't routed round. `mix` is the share of the move's time gone, 0 (`from`) to 1 (`to`).
 */
export function morphSchemaFrame(from: SchemaFrame, to: SchemaFrame, mix: number): SchemaFrame {
  if (mix >= 1) return to
  const phase = morphPhase(from, to, mix)
  const move = phase.move
  const {jumpers, previous, morphs, redrawn} = morphPlan(from, to)
  // How present a card that jumps is: fading out where it was, then in where it goes (`crossingCards`).
  const jumping = phase.arrive > 0 ? phase.arrive : phase.leave
  const before = new Map(from.tables.map(table => [table.change.id, table]))
  const after = new Set(to.tables.map(table => table.change.id))
  const tables: FrameTable[] = [
    ...to.tables.map(table => {
      const old = before.get(table.change.id)
      if (!old) return {...table, opacity: table.opacity * phase.arrive}
      if (jumpers.has(table.change.id)) return jumped(old, table, phase)
      const box = closing(lerpBox(old.box, table.box, move), old.box, old.columns, table.columns, phase.leave)
      return {
        ...table,
        box,
        header: lerp(old.header, table.header, move),
        opacity: lerp(old.opacity, table.opacity, move),
        columns: morphColumns(old.columns, table.columns, phase, box.height),
      }
    }),
    ...from.tables.filter(table => !after.has(table.change.id)).map(table => ({...table, opacity: table.opacity * phase.leave})),
  ]
  const placed = {from: places(from.tables), to: places(to.tables), now: places(tables)}
  // A link's end where it is in its own layout, carried along with its card and row to where they are now.
  const attach = (point: SchemaPoint, side: 'left' | 'right', table: string, row: string | undefined, own: Places): SchemaPoint => {
    const then = own.get(table),
      now = placed.now.get(table)
    if (!then || !now) return point
    const top = (place: NonNullable<typeof then>) => place.box.y + (row === undefined ? 0 : (place.tops.get(row) ?? 0))
    return {x: point.x + sideX(now.box, side) - sideX(then.box, side), y: point.y + top(now) - top(then)}
  }
  const ends = (link: FrameLink, own: Places): [SchemaPoint, SchemaPoint] => [
    attach(link.points[0]!, link.sides[0], link.dependent, link.dependentColumn, own),
    attach(link.points.at(-1)!, link.sides[1], link.principal, link.principalColumn, own),
  ]
  // A route's waypoints carried along with its ends: each by its ends' shifts, weighted by how near it is to each.
  const carried = (link: FrameLink, start: SchemaPoint, end: SchemaPoint): SchemaPoint[] => {
    const points = link.points
    const first = points[0]!,
      last = points.at(-1)!
    const interior = points.slice(1, -1).map((point, index) => {
      const share = (index + 1) / (points.length - 1)
      return {
        x: point.x + (start.x - first.x) * (1 - share) + (end.x - last.x) * share,
        y: point.y + (start.y - first.y) * (1 - share) + (end.y - last.y) * share,
      }
    })
    return [start, ...interior, end]
  }
  const taken = new Set([...previous.values()].map(link => link.key))
  // A link to a card that jumps is as present as the card.
  const endPresence = (link: FrameLink) => (jumpers.has(link.dependent) || jumpers.has(link.principal) ? jumping : 1)
  const links: FrameLink[] = [
    ...to.links.map(link => {
      const was = previous.get(link.key)
      const [startTo, endTo] = ends(link, placed.to)
      if (!was) return {...link, points: carried(link, startTo, endTo), opacity: link.opacity * Math.min(phase.arrive, endPresence(link))}
      const [startFrom, endFrom] = ends(was, placed.from)
      if (redrawn.has(link.key)) {
        // Drawn another way (`morphPlan`): on its new route as it fades in, else its old one as it fades out.
        if (phase.arrive > 0) {
          return {...link, points: carried(link, startTo, endTo), opacity: link.opacity * Math.min(phase.arrive, endPresence(link))}
        } else {
          return {
            ...was,
            key: link.key,
            points: carried(was, startFrom, endFrom),
            opacity: was.opacity * Math.min(phase.leave, endPresence(link)),
          }
        }
      }
      const morph = morphs.get(link.key)
      if (morph) {
        // Routed another way on the same sides: one route morphs into the other between its ends where they are now.
        const [start, end] = [lerpPoint(startFrom, startTo, move), lerpPoint(endFrom, endTo, move)]
        const {route, tracks} = morphAt(morph, move, start, end)
        return {...link, points: [start, ...route, end], tracks, opacity: lerp(was.opacity, link.opacity, move) * endPresence(link)}
      }
      // Drawn alike: each end and waypoint between where it was and where it goes, with the rows it joins.
      const points = [
        lerpPoint(startFrom, startTo, move),
        ...link.points.slice(1, -1).map((point, index) => lerpPoint(was.points[index + 1]!, point, move)),
        lerpPoint(endFrom, endTo, move),
      ]
      const tracks =
        was.tracks.length === link.tracks.length ? link.tracks.map((track, index) => lerp(was.tracks[index]!, track, move)) : link.tracks
      return {...link, points, tracks, opacity: lerp(was.opacity, link.opacity, move) * endPresence(link)}
    }),
    ...from.links
      .filter(link => !taken.has(link.key))
      .map(link => {
        const [start, end] = ends(link, placed.from)
        return {...link, points: carried(link, start, end), opacity: link.opacity * Math.min(phase.leave, endPresence(link))}
      }),
  ]
  const groups = morphGroups(from.groups, to.groups, phase, tables)
  const tagMove = {origin: from, to: to.tags.map(tag => tag.change.id), mix: move}
  return {
    ...to,
    // Drawn in the new layout's bounds throughout, as the stage lays it out and its kept view measures it as the new
    // layout lands (`useKeptView`): a card on its way from a larger layout is drawn past them until it arrives.
    width: to.width,
    height: to.height,
    // From where the tags are drawn, which a move interrupted mid-way has between its two heights.
    tagsTop: lerp(from.tagsTop ?? from.height, to.height, move),
    tables,
    links,
    groups,
    tags: morphTags(from.tags, to.tags, phase),
    tagMove,
  }
}
