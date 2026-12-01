// Where two sampled routes' segments cross.
import type {Point} from '../edge-arrows.js'

const cross = (o: Point, p: Point, q: Point) => (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x)

/**
 * Where segment `i` of `a` (from sample `i` to `i + 1`) crosses segment `j` of `b`, if it does. A proper crossing:
 * each passes from one side of the other to the other. Routes that run together (a shared trunk) or touch where they
 * part are collinear there and never cross. Or one passes through the other at one of its own samples, inside the
 * other's segment: a turn that ends on another route's run, then carries on across it. That is counted once, at the
 * segment the sample ends. (Two routes meeting at a sample of each, or crossing along a stretch they share, aren't
 * seen.)
 */
export function segmentCrossing(a: readonly Point[], i: number, b: readonly Point[], j: number): Point | undefined {
  const a1 = a[i],
    a2 = a[i + 1],
    b1 = b[j],
    b2 = b[j + 1]
  if (!a1 || !a2 || !b1 || !b2) return undefined
  const d1 = cross(b1, b2, a1),
    d2 = cross(b1, b2, a2)
  // Collinear: a shared trunk, which never crosses (the common case, rejected before any lengths are taken).
  if (d1 === 0 && d2 === 0) return undefined
  const d3 = cross(a1, a2, b1),
    d4 = cross(a1, a2, b2)
  const lengths = ((a2.x - a1.x) ** 2 + (a2.y - a1.y) ** 2) * ((b2.x - b1.x) ** 2 + (b2.y - b1.y) ** 2)
  const tiny = 1e-6 * Math.max(1, Math.sqrt(lengths))
  const strictly = (p: number, q: number) => p * q < 0 && Math.min(Math.abs(p), Math.abs(q)) > tiny
  if (strictly(d1, d2) && strictly(d3, d4)) {
    const t = d1 / (d1 - d2)
    return {x: a1.x + (a2.x - a1.x) * t, y: a1.y + (a2.y - a1.y) * t}
  }
  if (Math.abs(d2) <= tiny && strictly(d3, d4) && passes(a[i + 2], b1, b2, d1)) return a2
  if (Math.abs(d4) <= tiny && strictly(d1, d2) && passes(b[j + 2], a1, a2, d3)) return b2
  return undefined
}

/** Whether `next` (after a sample lying on the line from `p` to `q`) is strictly on the side opposite `side`. */
function passes(next: Point | undefined, p: Point, q: Point, side: number): boolean {
  if (!next || side === 0) return false
  const turn = cross(p, q, next)
  return turn * side < 0 && Math.abs(turn) > 1e-6 * Math.max(1, Math.hypot(q.x - p.x, q.y - p.y) * Math.hypot(next.x - p.x, next.y - p.y))
}
