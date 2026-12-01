// How a route is drawn: the bundle it routes in, in the diff and in the animation.
import type {Segment} from './context.js'

/** How a segment's bundle (`Segment.bundle`) is drawn in the diff and in the animation: `diff/own`, or one way in both. */
function drawings(segment: Segment): readonly [string, string] {
  const bundle = segment.bundle ?? 'unchanged'
  const [diff = bundle, own = diff] = bundle.split('/')
  return [diff, own]
}

/** Whether two routes are drawn alike in either mode: a crossing between them reads as one line crossing itself. */
export function drawnAlikeSomewhere(a: Segment, b: Segment): boolean {
  const [p, q] = [drawings(a), drawings(b)]
  return p[0] === q[0] || p[1] === q[1]
}
