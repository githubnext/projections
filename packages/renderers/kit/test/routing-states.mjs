// Routing in small hand-built states, for testing one pass at a time: an input from a few cards, the state routing has
// reached at any step of the pipeline, and `explorePasses`, which runs the pipeline checking invariants after every pass
// (as the machine kit's `explore` checks a machine's), so a failure names the pass that broke one.
import {routingContext} from '../dist/layout/routing/context.js'
import {passes, pipeline, runPipeline} from '../dist/layout/routing/pipeline.js'

/**
 * A routing input for a top-to-bottom layout: `cards` by ID as `[x, y, width, height]` (centres), and `edges` as
 * `[from, to]` or `[from, to, bundle]`, each relationship one segment.
 */
export function routingInput(cards, edges, {gap = 64.5} = {}) {
  const boxes = new Map(Object.entries(cards).map(([id, [x, y, width, height]]) => [id, {x, y, width, height}]))
  const layoutEdges = edges.map(([from, to, bundle], index) => ({id: `e${index}`, from, to, kind: 'uses', ...(bundle ? {bundle} : {})}))
  return {
    edges: layoutEdges,
    parts: new Map(layoutEdges.map(edge => [edge.id, [edge.id]])),
    ends: new Map(layoutEdges.map(edge => [edge.id, {from: edge.from, to: edge.to}])),
    // ELK's course, for a route that must go around: straight between the cards' middles.
    polylines: new Map(layoutEdges.map(edge => [edge.id, [boxes.get(edge.from), boxes.get(edge.to)].map(({x, y}) => ({x, y}))])),
    boxes,
    cards: new Set(boxes.keys()),
    direction: 'DOWN',
    gap,
  }
}

/** The routing state for `input` once the pipeline has run every pass before the first `pass` (none: before routing). */
export function stateBefore(input, pass) {
  const ctx = routingContext(input)
  for (const step of pipeline) {
    if (!('pass' in step)) continue
    if (step.pass === pass) break
    passes[step.pass].run(ctx)
  }
  return ctx
}

/** A segment of a state by its relationship's ID. */
export const segmentOf = (ctx, id) => ctx.segments.get(id)[0]

/**
 * Runs the whole pipeline on `input`, checking every named invariant (`(state, pass) => boolean`) after every pass, and
 * returns the state it leaves. An invariant that fails throws, naming itself and the pass that broke it.
 */
export function explorePasses(input, invariants) {
  const {ctx} = runPipeline(routingContext(input), {
    after: (pass, state, step) => {
      for (const [name, holds] of Object.entries(invariants)) {
        if (!holds(state, pass)) throw new Error(`"${name}" no longer holds after step ${step}, the ${pass} pass`)
      }
    },
  })
  return ctx
}
