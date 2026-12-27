// What a page glide (react/scope-glide.ts) shows of a block that arrives or leaves while the blocks both views draw
// slide past it: only the part none of them passes over, so their text never runs through each other. The kit's own
// timing, as glide-reveal.ts is: not part of its public API, so `index.ts` doesn't export it.
import type {Point} from './edge-arrows.js'
import type {GlideBox, GlideItem} from './scope-glide.js'
import {percentWhole} from './constants.js'
import {glideCoverOutsideShare, glideCoverSlackPx} from './constants/glide-cover.js'

const origin: Point = {x: 0, y: 0}

/**
 * Where each block of a glide starts (`items`, in document order), CSS px on screen from where the new view puts it:
 * from where it was, or the fold that stood for it, or, arriving without one, as far as the block it sits in; a block
 * that moves itself (`own`) only as far as that block.
 */
export function glideStarts<K>(items: Iterable<GlideItem<K>>): Map<K, Point> {
  const starts = new Map<K, Point>()
  for (const item of items) {
    const carried = (item.parent === undefined ? undefined : starts.get(item.parent)) ?? origin
    const source = item.was ?? item.from
    starts.set(item.key, source && !item.own ? {x: source.x - item.now.x, y: source.y - item.now.y} : carried)
  }
  return starts
}

/**
 * A block's straight path across a glide, on screen: its box as the change lands (`box`), and where it starts, CSS px
 * from there (`offset`). `mix` of the way through the change, it is drawn `offset` times `1 - mix` from its box.
 */
export interface GlidePath {
  /** Its box as the change lands. */
  box: GlideBox
  /** Where it starts, CSS px from its box. */
  offset: Point
}

/**
 * The path of a block the old view drew at `was` that leaves: where it was, closing into the fold that now presents it
 * (`into`) where there is one, at its own size.
 */
export function departurePath(was: GlideBox, into: GlideBox | undefined): GlidePath {
  const end = into ? {...was, x: into.x, y: into.y} : was
  return {box: end, offset: {x: was.x - end.x, y: was.y - end.y}}
}

/** A stretch of a block's height, CSS px from its top: its top, then its bottom. */
export type Band = readonly [top: number, bottom: number]

/** Where `path` puts its block's top left corner, `mix` of the way through the change. */
const cornerAt = (path: GlidePath, mix: number): Point => ({
  x: path.box.x + path.offset.x * (1 - mix),
  y: path.box.y + path.offset.y * (1 - mix),
})

/**
 * The share of the way (`a` to `b`, each 0 to 1 through the change) over which `value(mix)`, linear in `mix`, is
 * strictly between `low` and `high`: undefined if it never is.
 */
function within(value: (mix: number) => number, low: number, high: number, a: number, b: number): [number, number] | undefined {
  const [start, end] = [value(a), value(b)]
  if (start === end) {
    if (start > low && start < high) return [a, b]
    return undefined
  }
  // Where the line crosses each limit, in mix, ordered along the way.
  const at = (limit: number) => a + ((limit - start) / (end - start)) * (b - a)
  const [first, second] = start < end ? [at(low), at(high)] : [at(high), at(low)]
  const [from, to] = [Math.max(a, first), Math.min(b, second)]
  if (from < to) return [from, to]
  return undefined
}

/**
 * The stretch along `block`'s height that `mover`'s box passes over from `a` to `b` of the way through the change, both
 * on their straight paths: CSS px from the block's top, from wherever the mover is to wherever it gets in that stretch
 * of the way, over the part of it in which the two share more than `glideCoverSlackPx` across. It may reach past the
 * block's top or foot, or lie wholly beyond them. Undefined if they never share that much across.
 */
export function sweptBand(block: GlidePath, mover: GlidePath, a: number, b: number): Band | undefined {
  // The mover's place against the block's, along each axis: linear in mix, as both move in straight lines.
  const across = (mix: number) => cornerAt(mover, mix).x - cornerAt(block, mix).x
  const down = (mix: number) => cornerAt(mover, mix).y - cornerAt(block, mix).y
  const sharing = within(across, glideCoverSlackPx - mover.box.width, block.box.width - glideCoverSlackPx, a, b)
  if (!sharing) return undefined
  const [from, to] = [down(sharing[0]), down(sharing[1])]
  return [Math.min(from, to), Math.max(from, to) + mover.box.height]
}

/** `bands` merged where they meet or overlap, top first. */
function merged(bands: readonly Band[]): Band[] {
  const sorted = bands.toSorted((p, q) => p[0] - q[0])
  const joined: [number, number][] = []
  for (const [top, bottom] of sorted) {
    const last = joined.at(-1)
    if (last && top <= last[1]) last[1] = Math.max(last[1], bottom)
    else joined.push([top, bottom])
  }
  return joined
}

/** What of `[from, to]` `hidden` leaves, top first. */
function rest(from: number, to: number, hidden: readonly Band[]): Band[] {
  const shown: Band[] = []
  let top = from
  for (const [start, end] of merged(hidden)) {
    if (start > top) shown.push([top, start])
    top = Math.max(top, end)
  }
  if (top < to) shown.push([top, to])
  return shown
}

/** Whether `band` covers more of a block `height` CSS px tall than `glideCoverSlackPx` down: touching edges don't. */
const covers = (band: Band | undefined, height: number) =>
  band !== undefined && Math.min(band[1], height) - Math.max(band[0], 0) > glideCoverSlackPx

/**
 * What of `block` each of a glide's frames (`mixes`, 0 to 1 through the change, in order) shows when the blocks moving
 * past it (`movers`) are drawn over it, as stretches along its height, CSS px from its top. One that `arrives` shows
 * none of what any of them passes over from that frame on (to where it lands), so it is revealed as they leave its place
 * for good; one that leaves shows none of what any of them has passed over by then (since where it started), so it is
 * wiped where they have been. Either way no frame draws it under one, an arrival shows no less in each frame than in
 * the one before (a departure no more), and a departure played backwards draws an arrival's frames.
 *
 * The stretches reach as far past its top and foot as any of the movers that pass over it go (and a px more), so each
 * edge between what it shows and what it hides is a mover's, even where the mover is beyond the block: a player
 * interpolating between two frames moves that edge with the mover rather than toward the block's top or foot. Undefined
 * when none of them ever passes over it.
 */
export function shownBands(
  block: GlidePath,
  movers: readonly GlidePath[],
  mixes: readonly number[],
  arrives: boolean,
): Band[][] | undefined {
  const height = block.box.height
  const [first = 0, last = 1] = [mixes[0], mixes.at(-1)]
  // For each mover that passes over it, where it is as the change starts and lands, and what it passes over between each
  // frame and the next.
  const passing = movers.flatMap(mover => {
    const swept = mixes.slice(0, -1).map((mix, index) => sweptBand(block, mover, mix, mixes[index + 1] ?? last))
    if (!swept.some(band => covers(band, height))) return []
    return [{start: sweptBand(block, mover, first, first), end: sweptBand(block, mover, last, last), swept}]
  })
  if (!passing.length) return undefined
  const hiddenAt = (index: number): Band[] =>
    passing.flatMap(({start, end, swept}) => {
      const bands = arrives ? [...swept.slice(index), end] : [start, ...swept.slice(0, index)]
      return bands.filter(band => band !== undefined)
    })
  const hidden = mixes.map((_, index) => hiddenAt(index))
  // A fold, not a spread: a long table's rows pass over many blocks, and the bands would outnumber a call's arguments.
  const reach = hidden.flat().reduce((most, [top, bottom]) => Math.max(most, -top, bottom - height), 0) + 1
  return hidden.map(bands => rest(-reach, height + reach, bands))
}

/**
 * Where a stretch a frame doesn't show (`frames[index]` undefined, one hidden between two movers that meet) is drawn as
 * nothing, so a player interpolating between frames shrinks it into, or grows it out of, the edge that stays: the
 * nearest frame's that shows it (a later one, at the same distance), at whichever of its edges moves less toward the
 * frame beyond it, or its middle when there is none.
 */
function collapsed(frames: readonly (Band | undefined)[], index: number, height: number): Band {
  for (let distance = 1; distance < frames.length; distance++) {
    const step = frames[index + distance] ? 1 : -1
    const near = frames[index + step * distance]
    if (!near) continue
    const beyond = frames[index + step * (distance + 1)]
    const [top, bottom] = near
    if (!beyond) return [(top + bottom) / 2, (top + bottom) / 2]
    if (Math.abs(beyond[0] - top) <= Math.abs(beyond[1] - bottom)) return [top, top]
    return [bottom, bottom]
  }
  return [height, height]
}

/**
 * `mixes` (a glide's frames, evenly spaced in time) with `steps` frames to each between two of them, each as far
 * through the change as a player interpolating between them draws it: what a block's straight path puts there.
 */
export function denseMixes(mixes: readonly number[], steps: number): number[] {
  const last = mixes.at(-1)
  const dense = mixes.slice(0, -1).flatMap((mix, index) => {
    const next = mixes[index + 1] ?? mix
    return Array.from({length: steps}, (_, step) => mix + ((next - mix) * step) / steps)
  })
  return last === undefined ? dense : [...dense, last]
}

/**
 * A `clip-path` for each frame that draws only `shown` of a block (`shownBands`) `height` CSS px tall, all with as many
 * points, so a player interpolates each frame's into the next: each stretch a rectangle as wide as the block and as far
 * again either side (`glideCoverOutsideShare`), so what it draws past its sides stays, and a stretch a frame doesn't
 * show drawn as nothing, where it grows from or shrinks to (`collapsed`).
 */
export function bandClips(shown: readonly (readonly Band[])[], height: number): string[] {
  const count = Math.max(1, ...shown.map(bands => bands.length))
  const left = `${-glideCoverOutsideShare * percentWhole}%`
  const right = `${(1 + glideCoverOutsideShare) * percentWhole}%`
  const share = (px: number) => `${height > 0 ? (px / height) * percentWhole : 0}%`
  // Each stretch across the frames, the first and last kept as such (a frame's outermost stretches reach past the block,
  // `shownBands`), drawn as nothing where a frame shows fewer.
  const slotted = shown.map(bands =>
    bands.length < 2 ? [...bands] : [...bands.slice(0, -1), ...Array.from({length: count - bands.length}, () => undefined), bands.at(-1)],
  )
  const slots = Array.from({length: count}, (_, slot) => {
    const frames = slotted.map(bands => bands[slot])
    return frames.map((band, index) => band ?? collapsed(frames, index, height))
  })
  return shown.map((_, index) => {
    const padded = slots.map(frames => frames[index] ?? ([height, height] as const))
    const points = padded.flatMap(([top, bottom]) => [
      `${left} ${share(top)}`,
      `${right} ${share(top)}`,
      `${right} ${share(bottom)}`,
      `${left} ${share(bottom)}`,
    ])
    return `polygon(${points.join(', ')})`
  })
}
