// The end margin a kit frame drawn at an eased height takes on (react/frame-glide.ts), so the blocks after it stay
// where the new view puts them: what the page collapses it with included, at every moment a player draws, not only at
// the glide's frames. The kit's own timing, as glide-cover.ts is: not part of its public API.

/** One frame of a frame's eased box: when (`offset`, 0 to 1), how tall its border box is and its end margin, px. */
export interface FrameKeyframe {
  offset: number
  height: number
  margin: number
}

/** The margin two adjoining margins collapse to: the larger positive one plus the more negative one. */
export const collapsed = (a: number, b: number) => Math.max(a, b, 0) + Math.min(a, b, 0)

/**
 * The end margin that, collapsed with the next block's start margin (`next`, if one adjoins), leaves `gap` between
 * them: on the side of `next` the gap is (`above`), each side its own straight line, so a player easing between two
 * frames on one side keeps the gap exact.
 */
function marginOn(gap: number, next: number | undefined, above: boolean): number {
  // Two positive margins collapse to the larger; a negative one adds to the positive one; two negative ones, the
  // more negative.
  if (next === undefined) return gap
  else if (next >= 0 && above) return gap
  else if (next >= 0) return gap - next
  else if (above) return gap - next
  else return gap
}

/**
 * The keyframes of a frame laid out `height` px tall that is drawn `heights` px tall at the glide's evenly spaced
 * frames, its end margin taking up the difference so its own margin (`own`) collapsed with the next block's start
 * margin (`next`, if one adjoins) still leaves as much room after it as the new view does. Where the margin's side
 * changes between two frames, the frame where it does is written twice, one side each: there both give the same room,
 * so the switch moves nothing, and a player never eases across it.
 */
export function frameKeyframes(heights: readonly number[], height: number, own: number, next: number | undefined): FrameKeyframe[] {
  const room = next === undefined ? own : collapsed(own, next)
  const last = Math.max(1, heights.length - 1)
  const gapAt = (drawn: number) => room - (drawn - height)
  const above = (drawn: number) => next === undefined || gapAt(drawn) >= next
  return heights.flatMap((drawn, index): FrameKeyframe[] => {
    const frame = {offset: index / last, height: drawn, margin: marginOn(gapAt(drawn), next, above(drawn))}
    const before = heights[index - 1]
    if (before === undefined || next === undefined || above(before) === above(drawn)) return [frame]
    // Where the room after it is exactly the next block's margin, along the straight line between the two frames.
    const share = (gapAt(before) - next) / (gapAt(before) - gapAt(drawn))
    const turn = {offset: (index - 1 + share) / last, height: before + (drawn - before) * share}
    return [{...turn, margin: marginOn(next, next, above(before))}, {...turn, margin: marginOn(next, next, above(drawn))}, frame]
  })
}
