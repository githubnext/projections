// The rooms of a page glide's lists (glide-gaps.ts): where a list's blocks stack, and where each gap between the blocks
// both views draw starts and how long what comes or goes in it is, in each view. Internal to the kit: `glideGaps` is
// its public face.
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

/** A block's start along `axis`. */
export const startOf = (box: GlideBox, axis: GlideAxis) => (axis === 'y' ? box.y : box.x)
/** A block's size along `axis`. */
export const sizeOf = (box: GlideBox, axis: GlideAxis) => (axis === 'y' ? box.height : box.width)
/** A block's end along `axis`. */
const endOf = (box: GlideBox, axis: GlideAxis) => startOf(box, axis) + sizeOf(box, axis)
/** A block's middle across `axis`. */
const middleAcross = (box: GlideBox, axis: GlideAxis) => (axis === 'y' ? box.x + box.width / 2 : box.y + box.height / 2)

/** Whether anything of `box` shows: a block its clip hides whole shows nothing, anywhere. */
export const shows = (box: GlideBox) => box.width > 0 && box.height > 0

/** Whether `boxes`, in order, each start where the one before ends or later along `axis`: a stack. */
function stacks(boxes: readonly GlideBox[], axis: GlideAxis): boolean {
  return boxes.every((box, index) => {
    const before = boxes[index - 1]
    return before === undefined || startOf(box, axis) >= endOf(before, axis) - gapStackSlackPx
  })
}

/** The axis both views stack a list's blocks along (`before` and `after`, in order), down first; undefined for a grid. */
export function stackAxis(before: readonly GlideBox[], after: readonly GlideBox[]): GlideAxis | undefined {
  if (stacks(before, 'y') && stacks(after, 'y')) return 'y'
  if (stacks(before, 'x') && stacks(after, 'x')) return 'x'
  return undefined
}

/** A run of a list's blocks drawn at one end only, between two neighbors drawn at both (either may be missing). */
export interface Gap<K> {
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
export function gapMoveAcross<K>(gap: Gap<K>, axis: GlideAxis, edge: GlideGapBlock<unknown> | undefined): number {
  const moves = [moveAcross(gap.above, axis), moveAcross(gap.below, axis)].filter(move => move !== undefined)
  if (moves.length) return moves.reduce((sum, move) => sum + move, 0) / moves.length
  return moveAcross(edge, axis) ?? 0
}

/** A point `along` the axis and `across` it. */
export const pointOn = (axis: GlideAxis, along: number, across: number): Point =>
  axis === 'y' ? {x: across, y: along} : {x: along, y: across}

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
export function roomOf<K>(gap: Gap<K>, axis: GlideAxis, edge: GlideGapBlock<unknown> | undefined): Room {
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
    // Without the list's own box, what came or goes starts where it is drawn at its other end.
    const oldStart = listStart(edge?.was, was, axis)
    const newStart = listStart(edge?.now, now, axis)
    const start = oldStart ?? newStart ?? 0
    const end = newStart ?? start
    return {from: start, to: end, leaving: reach(was, axis, start), arriving: reach(now, axis, end)}
  }
}

/** Where a list starts along `axis` in one view: its own box's start (`list`), else its first block's, if it has any. */
function listStart(list: GlideBox | undefined, boxes: readonly GlideBox[], axis: GlideAxis): number | undefined {
  if (list) return startOf(list, axis)
  else if (boxes.length) return least(boxes, axis, 0)
  else return undefined
}
