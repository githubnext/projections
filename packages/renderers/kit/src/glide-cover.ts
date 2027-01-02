// What a page glide (react/scope-glide.ts) shows of a block that arrives or leaves while the blocks both views draw
// slide past it: only the part none of them passes over, so their text never runs through each other. The kit's own
// timing, as glide-reveal.ts is: not part of its public API, so `index.ts` doesn't export it.
import type {Point} from './edge-arrows.js'
import type {GlideBox, GlideItem} from './scope-glide.js'
import {percentWhole} from './constants.js'
import {crossover, showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import {glideCoverOutsideShare, glideCoverSlackPx, glideRewrapFade} from './constants/glide-cover.js'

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
  /** How far through the change it is first drawn, when it is drawn late: it passes over nothing before. */
  since?: number
  /** How far through the change it is drawn, when it is gone before the change lands: it passes over nothing after. */
  until?: number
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
  const [start, end] = [Math.max(a, mover.since ?? a), Math.min(b, mover.until ?? b)]
  if (end < start) return undefined
  const sharing = within(across, glideCoverSlackPx - mover.box.width, block.box.width - glideCoverSlackPx, start, end)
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
 * none of what any of them passes over from the frame before on (to where it lands), so it is revealed as they leave its
 * place for good; one that leaves shows none of what any of them has passed over by the frame after (since where it
 * started), so it is wiped where they have been. Reaching a frame further than the frame itself makes each frame hide
 * what is covered anywhere between it and the next, so a player interpolating between two never shows what a mover is
 * over then, even where it slides off the block across. The first and last frames hide only what is covered then, so
 * the block starts and lands as it is drawn. An arrival shows no less in each frame than in the one before (a
 * departure no more), and a departure played backwards draws an arrival's frames.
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
  const end = mixes.length - 1
  // Each mover that passes over it between some frame and the next.
  const passing = movers.filter(mover =>
    mixes.slice(0, -1).some((mix, index) => covers(sweptBand(block, mover, mix, mixes[index + 1] ?? last), height)),
  )
  if (!passing.length) return undefined
  // What a mover covers from the frame before `index` to where it lands, or from where it starts to the frame after: on
  // its straight path past the block, all of it is one stretch.
  const hiddenAt = (index: number): Band[] => {
    const [from, to] = arrives
      ? [mixes[index === end ? end : Math.max(0, index - 1)] ?? last, last]
      : [first, mixes[index === 0 ? 0 : Math.min(end, index + 1)] ?? first]
    return passing.flatMap(mover => {
      const band = sweptBand(block, mover, from, to)
      return band ? [band] : []
    })
  }
  const hidden = mixes.map((_, index) => hiddenAt(index))
  // A fold, not a spread: a long table's rows pass over many blocks, and the bands would outnumber a call's arguments.
  const reach = hidden.flat().reduce((most, [top, bottom]) => Math.max(most, -top, bottom - height), 0) + 1
  return hidden.map(bands => rest(-reach, height + reach, bands))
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

/** One keyframe of a clip: at which of a glide's frames (`shownBands`), and the `clip-path` drawn there. */
export interface BandClip {
  /** The frame's index: two keyframes at the same frame switch from one clip to the other there. */
  frame: number
  clipPath: string
}

/** Whether a player may interpolate between two frames' stretches: as many, each sharing some of the other's place. */
const alike = (a: readonly Band[], b: readonly Band[]) =>
  a.length === b.length &&
  a.every((band, index) => {
    const other = b[index]
    return other !== undefined && band[0] <= other[1] && other[0] <= band[1]
  })

/**
 * The `clip-path` keyframes that draw only `shown` of a block (`shownBands`) `height` CSS px tall: each stretch a
 * rectangle as wide as the block and as far again either side (`glideCoverOutsideShare`), so what it draws past its
 * sides stays. A player interpolates between two frames whose stretches are alike, moving each edge with the mover it
 * follows; where they aren't (two movers' stretches meet, or one starts or stops covering it), the earlier frame's clip
 * is held to the later frame and then replaced there, since each frame hides all that is covered until the next.
 */
export function bandClips(shown: readonly (readonly Band[])[], height: number): BandClip[] {
  const left = `${-glideCoverOutsideShare * percentWhole}%`
  const right = `${(1 + glideCoverOutsideShare) * percentWhole}%`
  const share = (px: number) => `${height > 0 ? (px / height) * percentWhole : 0}%`
  const polygon = (bands: readonly Band[]) => {
    const drawn: readonly Band[] = bands.length ? bands : [[height, height]]
    const points = drawn.flatMap(([top, bottom]) => [
      `${left} ${share(top)}`,
      `${right} ${share(top)}`,
      `${right} ${share(bottom)}`,
      `${left} ${share(bottom)}`,
    ])
    return `polygon(${points.join(', ')})`
  }
  return shown.flatMap((bands, frame) => {
    const previous = shown[frame - 1]
    const held = previous && !alike(previous, bands) ? [{frame, clipPath: polygon(previous)}] : []
    return [...held, {frame, clipPath: polygon(bands)}]
  })
}

/**
 * How present a block whose text the new view wraps differently is drawn, `mix` of the way through the change: as the
 * old view wrapped it (`old`), easing out over the `glideRewrapFade` of the change just before it turns
 * (`showsAfter`), and as the new view wraps it, easing in over as much just after. Never both at once, so its two
 * layouts never share a frame, and each runs straight into the turn, so the text dissolves into its new lines within
 * a few frames rather than dimming for half the change.
 */
export function rewrapPresence(mix: number, old: boolean): number {
  if (old === showsAfter(mix)) return 0
  if (old) return 1 - Math.min(1, Math.max(0, (mix - crossover + glideRewrapFade) / glideRewrapFade)) ** 2
  else return 1 - (1 - Math.min(1, (mix - crossover) / glideRewrapFade)) ** 2
}

/**
 * `frames` (a glide's, in time order, each `mix` of the way through the change) with one more where the change turns
 * (`crossover`) when none falls there, its time and mix found between the two around it, as a player interpolating
 * them draws it: a block's old wrap fades out to nothing there and its new wrap fades in from there
 * (`rewrapPresence`), so the two are never drawn between the same two frames.
 */
export function withTurn<F extends {offset: number; mix: number}>(frames: readonly F[], at: (offset: number, mix: number) => F): F[] {
  const index = frames.findIndex(frame => frame.mix >= crossover)
  const [before, after] = [frames[index - 1], frames[index]]
  if (!before || !after || after.mix === crossover) return [...frames]
  const share = (crossover - before.mix) / (after.mix - before.mix)
  return [...frames.slice(0, index), at(before.offset + (after.offset - before.offset) * share, crossover), ...frames.slice(index)]
}
