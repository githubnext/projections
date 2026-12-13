// Whether moving between two layouts would pass one card or boundary through another.
import type {GraphLayout} from '../layout.js'
import {collisionTolerance} from '../constants.js'

/** Where on [0, 1] a linear function from `start` (at 0) to `end` (at 1) is below zero, if anywhere. */
function belowZero(start: number, end: number): [number, number] | undefined {
  if (start < 0 && end < 0) return [0, 1]
  if (start >= 0 && end >= 0) return undefined
  const root = start / (start - end)
  return start < 0 ? [0, root] : [root, 1]
}

/**
 * Whether interpolating every row both layouts place, its centre and size, from `a` to `b` ever overlaps two rows
 * neither of which contains the other. Exact: centres and sizes are linear in the move's mix, so on each axis the
 * mixes where two boxes overlap form one interval. With `only`, just the pairs that row is one of.
 */
export function moveCollides(a: GraphLayout, b: GraphLayout, only?: string): boolean {
  if (a === b) return false
  const parent = new Map<string, string>()
  for (const layout of [a, b]) for (const [group, children] of layout.groups) for (const child of children) parent.set(child, group)
  const within = (child: string, ancestor: string) => {
    for (let at = parent.get(child), seen = 0; at !== undefined && seen < parent.size; at = parent.get(at), seen++) {
      if (at === ancestor) return true
    }
    return false
  }
  const ids = [...a.points.keys()].filter(id => b.points.has(id))
  const boxOf = (layout: GraphLayout, id: string) => ({...layout.points.get(id)!, ...layout.sizes.get(id)!})
  const boxes = ids.map(id => ({id, from: boxOf(a, id), to: boxOf(b, id)}))
  const collide = (p: (typeof boxes)[number], q: (typeof boxes)[number]) => {
    if (within(p.id, q.id) || within(q.id, p.id)) return false
    let span: [number, number] = [0, 1]
    for (const [axis, extent] of [
      ['x', 'width'],
      ['y', 'height'],
    ] as const) {
      // Overlap on an axis: |Δcentre| < half the summed extents, less the collisionTolerance.
      const gap = (box: typeof p.from, other: typeof p.from, sign: number) =>
        sign * (box[axis] - other[axis]) - (box[extent] + other[extent]) / 2 + collisionTolerance
      for (const sign of [1, -1]) {
        const below = belowZero(gap(p.from, q.from, sign), gap(p.to, q.to, sign))
        if (!below) {
          span = [1, 0]
          break
        }
        span = [Math.max(span[0], below[0]), Math.min(span[1], below[1])]
      }
      if (span[0] >= span[1]) break
    }
    return span[0] < span[1]
  }
  if (only !== undefined) {
    const row = boxes.find(box => box.id === only)
    return row !== undefined && boxes.some(other => other !== row && collide(row, other))
  }
  for (let i = 0; i < boxes.length; i++) {
    for (let j = i + 1; j < boxes.length; j++) {
      if (collide(boxes[i]!, boxes[j]!)) return true
    }
  }
  return false
}
