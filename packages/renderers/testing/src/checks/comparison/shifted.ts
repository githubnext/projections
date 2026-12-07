// Where items moved between two loads of one view, less how far each was scrolled between them.
import type {EntitySample} from '../../types.js'

/** How far two half-pixel roundings may set a sample off its true position, in px. */
const roundings = 0.5
/** A scroll smaller than this, in px, is none: floating point's noise, or `-0`. */
const noScroll = 1e-6
const settled = (delta: number) => (Math.abs(delta) < noScroll ? 0 : delta)

/**
 * Where items moved between two loads, less how far each was scrolled between them (`scroll`, measured with each, by
 * the boxes around it): a view scrolled to a change below the fold moves everything in it by that much, which is a
 * scroll, not a shift, and a box scrolled beside an item moves nothing.
 */
export function shifted(
  on: Map<string, EntitySample>,
  off: Map<string, EntitySample>,
  where: string,
  scrollOn: ReadonlyMap<string, readonly [number, number]> = new Map(),
  scrollOff: ReadonlyMap<string, readonly [number, number]> = new Map(),
): string[] {
  const failures: string[] = []
  for (const [key, sample] of on) {
    const other = off.get(key)
    const [onX, onY] = scrollOn.get(key) ?? [0, 0]
    const [offX, offY] = scrollOff.get(key) ?? [0, 0]
    // A delta under `noScroll` is floating point's noise: none, compared exactly.
    const [dx, dy] = [settled(offX - onX), settled(offY - onY)]
    const [x, y, width, height] = sample.box
    // Samples are rounded to half pixels and scrolls aren't: an axis scrolled between the loads may be off by both
    // roundings; one that didn't scroll, and every size, compare exactly.
    const near = (a: number, b: number, scrolled: number) => Math.abs(a - b) <= (scrolled === 0 ? 0 : roundings)
    if (other && !(near(x - dx, other.box[0], dx) && near(y - dy, other.box[1], dy) && width === other.box[2] && height === other.box[3])) {
      failures.push(
        `${where}, "${key}" is at [${other.box.join(', ')}] without highlighting but [${sample.box.join(', ')}] with it: status must not move or resize anything.`,
      )
    }
  }
  return failures
}
