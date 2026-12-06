// Back edges and self-loops routed round a laid-out graph (see `breakCycles`).
import {routeBackEdges} from './back-edges.js'
import {cycleFrame, type CycleRouting} from './cycle-frame.js'
import {routeSelfLoops} from './self-loops.js'

/**
 * Routes back edges (see `routeBackEdges`) and self-loops (see `routeSelfLoops`) and adds them to `routes` and `ports`.
 * Returns how far, across and along the layers, they reach, for the drawing's size.
 */
export function routeCycles(input: CycleRouting): {across: number; along: number} {
  const frame = cycleFrame(input.direction)
  // Self-loops first, so back edges' lanes and runs keep clear of them as of every other route.
  const loops = routeSelfLoops(input, frame)
  const back = routeBackEdges(input, frame)
  return {across: Math.max(back.across, loops.across), along: back.along}
}
