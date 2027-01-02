// Where a block drawn at only one end of a page's view change goes at the other: in a list, it never stands still while
// its neighbors slide across it. At the end that doesn't draw it, it sits at the average of its nearest neighbors drawn
// at both ends (above and below it, in list order), and it travels with them, growing into the room they open as it
// arrives, or shrinking out of the room they close as it leaves. Framework-free: the page glide
// (`react/scope-glide.ts`) gives it the boxes it measured and plays what it returns.
import type {Point} from './edge-arrows.js'
import type {GlideBox} from './scope-glide.js'
import {gapStackSlackPx} from './constants/glide-gaps.js'

/** The axis a list stacks its blocks along: down (`y`), or across (`x`). */
export type GlideAxis = 'x' | 'y'

/** One block of a list across a view change: its box in the old view (`was`), the new one (`now`), or both. */
export interface GlideGapBlock<K> {
  /** The block. */
  key: K
  /** Its box in the old view, on screen; absent when only the new view draws it. */
  was?: GlideBox | undefined
  /** Its box in the new view, on screen; absent when only the old view drew it. */
  now?: GlideBox | undefined
  /**
   * What of it showed in the old view, on screen, where a clip cut it: a block caught growing in or shrinking out by a
   * switch reversed partway. Its list stacks, and its gap's room is, by what showed; it is placed by its whole box.
   */
  shown?: GlideBox | undefined
}

/**
 * Where a block drawn at only one end of a view change is drawn at the other, in the gap its neighbors leave it
 * (`glideGaps`), and how much of it shows on the way (`glideGapInset`). The blocks that arrive in one gap move as one
 * run, and so do those that leave it: every block of a run has the same `offset`, and the run shows through a window
 * in the middle of it that grows (or shrinks) with the room its neighbors open (or close).
 */
export interface GlideGapPlace {
  /** The axis its list stacks along, which it grows and shrinks along. */
  axis: GlideAxis
  /**
   * How far from its box at the end that draws it, CSS px on screen, it is drawn at the end that doesn't: for an
   * arrival, where it starts, from where it goes; for a departure, where it ends, from where it was.
   */
  offset: Point
  /** Its size along the axis, CSS px on screen. */
  size: number
  /** Whether only the new view draws it (it arrives), rather than only the old one (it leaves). */
  arrives: boolean
  /** How long its run is along the axis, CSS px on screen: the room it fills once it has arrived, or before it leaves. */
  run: number
  /** Where it starts in its run, CSS px on screen from the run's start. */
  at: number
}

/** How much of a block is hidden at its start and at its end along its list's axis, CSS px (`glideGapInset`). */
export interface GlideGapInset {
  /** Hidden from its start: negative past it, where it draws nothing. */
  start: number
  /** Hidden from its end: negative past it, where it draws nothing. */
  end: number
}

/** A block's start along `axis`. */
const startOf = (box: GlideBox, axis: GlideAxis) => (axis === 'y' ? box.y : box.x)
/** A block's size along `axis`. */
const sizeOf = (box: GlideBox, axis: GlideAxis) => (axis === 'y' ? box.height : box.width)
/** A block's end along `axis`. */
const endOf = (box: GlideBox, axis: GlideAxis) => startOf(box, axis) + sizeOf(box, axis)
/** A block's middle across `axis`. */
const middleAcross = (box: GlideBox, axis: GlideAxis) => (axis === 'y' ? box.x + box.width / 2 : box.y + box.height / 2)

/** Whether anything of `box` shows: a block its clip hides whole shows nothing, anywhere. */
const shows = (box: GlideBox) => box.width > 0 && box.height > 0

/** Whether `boxes`, in order, each start where the one before ends or later along `axis`: a stack. */
function stacks(boxes: readonly GlideBox[], axis: GlideAxis): boolean {
  return boxes.every((box, index) => {
    const before = boxes[index - 1]
    return before === undefined || startOf(box, axis) >= endOf(before, axis) - gapStackSlackPx
  })
}

/** The axis both views stack a list's blocks along (`before` and `after`, in order), down first; undefined for a grid. */
function stackAxis(before: readonly GlideBox[], after: readonly GlideBox[]): GlideAxis | undefined {
  if (stacks(before, 'y') && stacks(after, 'y')) return 'y'
  if (stacks(before, 'x') && stacks(after, 'x')) return 'x'
  return undefined
}

/** A run of a list's blocks drawn at one end only, between two neighbors drawn at both (either may be missing). */
interface Gap<K> {
  /** The nearest neighbor before it drawn at both ends. */
  above?: GlideGapBlock<K> | undefined
  /** The nearest neighbor after it drawn at both ends. */
  below?: GlideGapBlock<K> | undefined
  /** What only the old view drew in it, in its order, each with its old box and what of it showed (`GlideGapBlock.shown`). */
  leaving: {key: K; was: GlideBox; shown: GlideBox}[]
  /** What only the new view draws in it, in its order, each with its new box. */
  arriving: {key: K; now: GlideBox}[]
}

/** How far across `axis` `block` moves from the old view to the new one, CSS px. */
const moveAcross = (block: {was?: GlideBox | undefined; now?: GlideBox | undefined} | undefined, axis: GlideAxis) =>
  block?.was && block.now ? middleAcross(block.now, axis) - middleAcross(block.was, axis) : undefined

/**
 * How far across the axis a gap's blocks move from the old view to the new one: as its neighbors do, on average, or as
 * the list (`edge`) does without them.
 */
function gapMoveAcross<K>(gap: Gap<K>, axis: GlideAxis, edge: GlideGapBlock<unknown> | undefined): number {
  const moves = [moveAcross(gap.above, axis), moveAcross(gap.below, axis)].filter(move => move !== undefined)
  if (moves.length) return moves.reduce((sum, move) => sum + move, 0) / moves.length
  return moveAcross(edge, axis) ?? 0
}

/** A point `along` the axis and `across` it. */
const pointOn = (axis: GlideAxis, along: number, across: number): Point => (axis === 'y' ? {x: across, y: along} : {x: along, y: across})

/** Where a gap's room starts along the axis in the old view and the new one, and how long each run in it is. */
interface Room {
  /** Where the room starts in the old view. */
  from: number
  /** Where it starts in the new view. */
  to: number
  /** How long the run that leaves is: the room it filled in the old view. */
  leaving: number
  /** How long the run that arrives is: the room it fills in the new view. */
  arriving: number
}

/** The least start of `boxes` along `axis`, or `fallback` without any. */
const least = (boxes: readonly GlideBox[], axis: GlideAxis, fallback: number) =>
  boxes.length ? Math.min(...boxes.map(box => startOf(box, axis))) : fallback

/** The most end of `boxes` along `axis` past `from`, or 0 without any. */
const reach = (boxes: readonly GlideBox[], axis: GlideAxis, from: number) => Math.max(0, ...boxes.map(box => endOf(box, axis) - from))

/** What of a neighbor bounds its gap in the old view: what showed of it, if a clip cut it, else its box. */
function edgeOf<K>(neighbor: GlideGapBlock<K> | undefined): GlideBox | undefined {
  if (!neighbor?.shown) return neighbor?.was
  else if (shows(neighbor.shown)) return neighbor.shown
  else return undefined
}

/**
 * A gap's room (`Room`): between its neighbors' facing edges; with a neighbor before it only (or, without either, the
 * list's start, `edge`), from that, as far as what is in it reaches; with one after it only, back from that.
 */
function roomOf<K>(gap: Gap<K>, axis: GlideAxis, edge: GlideGapBlock<unknown> | undefined): Room {
  const {above, below} = gap
  const was = gap.leaving.map(block => block.shown).filter(shows)
  const now = gap.arriving.map(block => block.now)
  // A neighbor's edge in the old view is where what showed of it ended; one that showed nothing bounds nothing.
  const aboveWas = edgeOf(above)
  const belowWas = edgeOf(below)
  if (aboveWas && above?.now) {
    const [from, to] = [endOf(aboveWas, axis), endOf(above.now, axis)]
    const leaving = belowWas ? startOf(belowWas, axis) - from : reach(was, axis, from)
    const arriving = below?.now ? startOf(below.now, axis) - to : reach(now, axis, to)
    return {from, to, leaving, arriving}
  } else if (belowWas && below?.now) {
    const [from, to] = [least(was, axis, startOf(belowWas, axis)), least(now, axis, startOf(below.now, axis))]
    return {from, to, leaving: startOf(belowWas, axis) - from, arriving: startOf(below.now, axis) - to}
  } else {
    const start = edge?.was ? startOf(edge.was, axis) : least(was, axis, 0)
    const end = edge?.now ? startOf(edge.now, axis) : least(now, axis, start)
    return {from: start, to: end, leaving: reach(was, axis, start), arriving: reach(now, axis, end)}
  }
}

/**
 * The runs of blocks drawn at one end only between the blocks both ends draw, in a list's old order (`before`) and its
 * new order (`after`). Undefined when the blocks both draw aren't in the same order in both.
 */
function gapsOf<K>(before: readonly GlideGapBlock<K>[], after: readonly GlideGapBlock<K>[]): Gap<K>[] | undefined {
  const inAfter = new Set(after.map(({key}) => key))
  const inBefore = new Set(before.map(({key}) => key))
  const kept = after.filter(block => inBefore.has(block.key) && block.was !== undefined && block.now !== undefined)
  const keptKeys = new Set(kept.map(({key}) => key))
  const keptBefore = before.filter(({key}) => keptKeys.has(key))
  if (keptBefore.some((block, index) => block.key !== kept[index]?.key)) return undefined
  // Each neighbor as the old view listed it, with what of it showed there.
  const gaps: Gap<K>[] = Array.from({length: kept.length + 1}, (_, index) => ({
    above: keptBefore[index - 1],
    below: keptBefore[index],
    leaving: [],
    arriving: [],
  }))
  let seen = 0
  for (const block of before) {
    if (keptKeys.has(block.key)) seen += 1
    else if (!inAfter.has(block.key) && block.was && !block.now) {
      gaps[seen]?.leaving.push({key: block.key, was: block.was, shown: block.shown ?? block.was})
    }
  }
  seen = 0
  for (const block of after) {
    if (keptKeys.has(block.key)) seen += 1
    else if (!inBefore.has(block.key) && block.now && !block.was) gaps[seen]?.arriving.push({key: block.key, now: block.now})
  }
  return gaps.filter(gap => gap.leaving.length || gap.arriving.length)
}

/**
 * Where each block of a list drawn at only one end of a view change is drawn at the other (`GlideGapPlace`): in the gap
 * between its nearest neighbors drawn at both ends, so it travels with them. `before` is the list's blocks in the old
 * view, in order, and `after` in the new one; a block both draw is in both, with both its boxes. `edge` is the block
 * that holds the list, for a run with no neighbor on either side, which starts where the list does. A single block
 * arriving between two neighbors that touched starts where they touched, halfway between them, and grows into the
 * room they open; a run of them shares that room in order. What leaves does the same, backwards, and where a gap both
 * loses and gains blocks (a fold opening into the rows it held), what leaves closes before what arrives opens, in the
 * same room. Empty for a list whose blocks don't stack along one axis in both views (a grid that wraps), or whose blocks
 * both views draw change order.
 */
export function glideGaps<K>(
  before: readonly GlideGapBlock<K>[],
  after: readonly GlideGapBlock<K>[],
  edge?: GlideGapBlock<unknown>,
): Map<K, GlideGapPlace> {
  const placed = new Map<K, GlideGapPlace>()
  const gaps = gapsOf(before, after)
  if (gaps === undefined || gaps.length === 0) return placed
  const axis = stackAxis(
    // What its clip hides whole takes no place in the stack.
    before.flatMap(({was, shown}) => {
      if (shown) return shows(shown) ? [shown] : []
      return was ?? []
    }),
    after.flatMap(({now}) => now ?? []),
  )
  if (!axis) return placed
  for (const gap of gaps) {
    const room = roomOf(gap, axis, edge)
    const across = gapMoveAcross(gap, axis, edge)
    // What leaves fills the room's start, closing to nothing where the room starts in the new view; what arrives
    // follows it, opening from where the room ended in the old view. Each run's middle is its window's middle.
    const leaves = pointOn(axis, room.to - room.from - room.leaving / 2, across)
    const arrives = pointOn(axis, room.from + room.leaving - room.to - room.arriving / 2, 0 - across)
    for (const {key, was} of gap.leaving) {
      const at = startOf(was, axis) - room.from
      placed.set(key, {axis, offset: leaves, size: sizeOf(was, axis), arrives: false, run: room.leaving, at})
    }
    for (const {key, now} of gap.arriving) {
      const at = startOf(now, axis) - room.to
      placed.set(key, {axis, offset: arrives, size: sizeOf(now, axis), arrives: true, run: room.arriving, at})
    }
  }
  return placed
}

/**
 * How much of a block in a gap (`place`) is hidden at its start and its end along its list's axis, `mix` of the way
 * through the change, CSS px on screen: its run shows through a window in the middle of it as long as the run times how
 * far it has arrived (or how far from leaving it is), so what shows of a gap's runs fills the room its neighbors leave
 * and no more. Both are linear in `mix`, so a player's interpolation between frames draws them exactly; past the block's
 * own edges they are negative, where it draws nothing.
 */
export function glideGapInset(place: Pick<GlideGapPlace, 'size' | 'arrives' | 'run' | 'at'>, mix: number): GlideGapInset {
  const shown = Math.min(1, Math.max(0, place.arrives ? mix : 1 - mix))
  const hidden = (place.run * (1 - shown)) / 2
  return {start: hidden - place.at, end: place.at + place.size - (place.run - hidden)}
}
