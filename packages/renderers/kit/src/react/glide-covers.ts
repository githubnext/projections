// What of a block that arrives or leaves the page glide draws while the blocks both views draw slide past it
// (`shownBands`): only what none of them passes over, so their text never runs through each other.
import type {Point} from '../edge-arrows.js'
import type {GlideBox, GlideItem, GlideStep} from '../scope-glide.js'
import {bandClips, denseMixes, glideStarts, shownBands, type BandClip, type GlidePath} from '../glide-cover.js'
import {glideCoverSlackPx, glideCoverSteps} from '../constants/glide-cover.js'
import {clipBounds, inkBoxes, within as shownWithin} from './glide-ink.js'
import {glideLeastMovePx} from '../constants.js'

/**
 * A block both views draw, which something that arrives or leaves may pass, or be passed by: as it moves across the
 * change, or as what moves goes by where it stays, or where it is drawn larger than it was.
 */
export interface Mover {
  key: Element
  /** The block that carries it. */
  carrier: Element | undefined
  /**
   * Whether it moves exactly as its carrier does and lies inside it, so its carrier's box stands for it wherever the
   * carrier is a mover.
   */
  rigid: boolean
  path: GlidePath
}

const travels = (offset: Point) => Math.max(Math.abs(offset.x), Math.abs(offset.y)) >= glideLeastMovePx

/** Whether `element` is drawn at all: not hidden, and not wholly transparent. */
function drawn(element: Element): boolean {
  const style = getComputedStyle(element)
  return style.visibility !== 'hidden' && Number(style.opacity) > 0
}

/** Whether `element` already clips itself, which a clip of the glide's would replace. */
export const clipsItself = (element: Element) => getComputedStyle(element).clipPath !== 'none'

/** Whether `inner` lies inside `outer`, give or take the glide's slack. */
const within = (inner: GlideBox, outer: GlideBox) =>
  inner.x >= outer.x - glideCoverSlackPx &&
  inner.y >= outer.y - glideCoverSlackPx &&
  inner.x + inner.width <= outer.x + outer.width + glideCoverSlackPx &&
  inner.y + inner.height <= outer.y + outer.height + glideCoverSlackPx

/**
 * The blocks of a glide (`items`) both views draw that are drawn, with each one's path on screen, by what it draws
 * (`inkBoxes`), in parts, leaving out what is drawn only late (`late`, a block drawn again), which passes over nothing.
 */
export function glideMovers(items: readonly GlideItem<Element>[], late: (element: Element) => boolean = () => false): Mover[] {
  const starts = glideStarts(items)
  // What goes its own way from the nearest block it sits in that glides covers for itself, as a mover of its own.
  const startOf = (element: Element | null): Point | undefined => {
    for (let at = element; at; at = at.parentElement) {
      const start = starts.get(at)
      if (start) return start
    }
    return undefined
  }
  const apart = (element: Element) => {
    const [own, held] = [starts.get(element), startOf(element.parentElement)]
    return own !== undefined && held !== undefined && travels({x: own.x - held.x, y: own.y - held.y})
  }
  const {ink, parts} = inkBoxes(late, apart)
  // Clipped only by what moves with it (nearest start the same as its own): a clip that stays while it moves doesn't.
  const shows = (item: GlideItem<Element>, start: Point) =>
    clipBounds(element => {
      const at = startOf(element)
      return at !== undefined && !travels({x: at.x - start.x, y: at.y - start.y})
    })(item.key.parentElement)
  const movers: Mover[] = []
  const listed = new Map<Element, GlidePath>()
  for (const item of items) {
    const start = starts.get(item.key)
    if (!item.was || item.own || !start || !item.now.width || !item.now.height || !drawn(item.key)) continue
    const box = ink(item.key)
    if (!box) continue
    const carrier = item.parent === undefined ? undefined : listed.get(item.parent)
    // Its carrier stands for it only if it moves as the carrier does and draws inside it, never past it.
    const rigid =
      carrier !== undefined && !travels({x: start.x - carrier.offset.x, y: start.y - carrier.offset.y}) && within(box, carrier.box)
    listed.set(item.key, {box, offset: start})
    // Each part of what it draws covers on its own: one box around them all would cover the gaps between them too.
    // As far as what clips it around it shows it.
    const bounds = shows(item, start)
    for (const part of parts(item.key)) {
      const shown = shownWithin(part, bounds)
      if (shown) movers.push({key: item.key, carrier: item.parent, rigid, path: {box: shown, offset: start}})
    }
  }
  return movers
}

/** The span a path's box covers along one axis over the whole change. */
function reach(path: GlidePath, axis: 'x' | 'y'): [number, number] {
  const size = axis === 'x' ? path.box.width : path.box.height
  const [at, from] = [path.box[axis], path.box[axis] + path.offset[axis]]
  return [Math.min(at, from), Math.max(at, from) + size]
}

const meet = (a: [number, number], b: [number, number]) => a[0] < b[1] && b[0] < a[1]

/**
 * The `clip-path` keyframes over a glide's frames (`mixes`) for a block on `path` that `arrives` or leaves, so it shows
 * only what no mover passes over (`shownBands`, `bandClips`); undefined when none does. `nested` says whether an element holds the block
 * or is held by it: those move with it rather than past it. A mover that moves only as its carrier does is the
 * carrier's, unless the carrier holds the block. One that stays covers it where the block moves past it (with the block
 * it sits in, say, as the page keeps the reader's row where it was), or where it is drawn larger than it was.
 */
export function coverClips(
  movers: readonly Mover[],
  path: GlidePath,
  mixes: readonly number[],
  arrives: boolean,
  nested: (element: Element) => boolean,
): BandClip[] | undefined {
  const [across, down] = [reach(path, 'x'), reach(path, 'y')]
  const passing = movers.flatMap(mover => {
    if (!meet(across, reach(mover.path, 'x')) || !meet(down, reach(mover.path, 'y')) || nested(mover.key)) return []
    if (mover.rigid && mover.carrier && !nested(mover.carrier)) return []
    return [mover.path]
  })
  if (!passing.length) return undefined
  const shown = shownBands(path, passing, mixes, arrives)
  return shown && bandClips(shown, path.box.height)
}

/**
 * The keyframes, evenly spaced in time, of the `clip-path` that keeps a block on `path` that `arrives` or leaves out
 * from under the movers (`coverClips`) over a glide whose own frames are `mixes`: `glideCoverSteps` to each of them, so
 * where two edges meet between the glide's frames, the clip follows closely. None where nothing passes over it.
 */
export function coverKeyframes(
  movers: readonly Mover[],
  path: GlidePath,
  mixes: readonly number[],
  arrives: boolean,
  nested: (element: Element) => boolean,
): Keyframe[] | undefined {
  const dense = denseMixes(mixes, glideCoverSteps)
  const last = Math.max(1, dense.length - 1)
  return coverClips(movers, path, dense, arrives, nested)?.map(({frame, clipPath}) => ({offset: frame / last, clipPath}))
}

/**
 * The keyframes that draw a block arriving (`step`, from its `item`) only where no mover passes over it
 * (`coverKeyframes`), over the glide's frames (`mixes`), its path starting where the glide starts it (`starts`); none
 * where nothing passes over it, or it clips itself.
 */
export function arrivalClips(
  movers: readonly Mover[],
  step: GlideStep<Element>,
  item: GlideItem<Element> | undefined,
  starts: ReadonlyMap<Element, Point>,
  mixes: readonly number[],
): Keyframe[] | undefined {
  if (!item || clipsItself(step.key)) return undefined
  const path = {box: item.now, offset: starts.get(step.key) ?? {x: 0, y: 0}}
  const nested = (mover: Element) => mover.contains(step.key) || step.key.contains(mover)
  return coverKeyframes(movers, path, mixes, true, nested)
}

/**
 * Whether `mover` moves with what is drawn leaving of the block `element` the old view drew (`parents`, each block's
 * holder then): it is the block, holds it, or held it.
 */
export function leavesWith(parents: ReadonlyMap<Element, Element>, element: Element, mover: Element): boolean {
  return mover === element || element.contains(mover) || heldBy(parents, element, mover)
}

/**
 * Whether `mover` held the block `element` the old view drew (`parents`, each block's holder then), and so moves with
 * what is drawn leaving of it rather than past it.
 */
export function heldBy(parents: ReadonlyMap<Element, Element>, element: Element, mover: Element): boolean {
  for (let holder = parents.get(element); holder; holder = parents.get(holder)) {
    if (holder === mover) return true
  }
  return false
}

/** A ghost's `clip-path` keyframes (`coverKeyframes`), unless it clips itself. */
export function ghostClips(ghost: Element, clips: Keyframe[] | undefined): Keyframe[] | undefined {
  return clips && !clipsItself(ghost) ? clips : undefined
}
