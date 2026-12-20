// Routing in small hand-built states, for testing one pass at a time: an input from a few cards, the state routing has
// reached at any step of the pipeline, and `explorePasses`, which runs the pipeline checking invariants after every pass
// (as the machine kit's `explore` checks a machine's), so a failure names the pass that broke one.
import {routingContext} from '../dist/layout/routing/context.js'
import {checkDrawn, passes, pipeline, routingChecks, runPipeline} from '../dist/layout/routing/pipeline.js'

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
    passes[step.pass].run(ctx, ctx.state)
  }
  return ctx
}

/** A segment of a state by its relationship's ID. */
export const segmentOf = (ctx, id) => ctx.state.segments.get(id)[0]

/**
 * Runs the whole pipeline on `input`, checking every named invariant (`(state, pass) => boolean`) after every pass, and
 * that no pass leaves a stale drawing (`routingChecks.drawn`), and returns the state it leaves. An invariant that fails
 * throws, naming itself and the pass that broke it.
 */
export function explorePasses(input, invariants) {
  routingChecks.drawn = true
  try {
    return explore(input, invariants)
  } finally {
    routingChecks.drawn = false
  }
}

function explore(input, invariants) {
  const ctx = routingContext(input)
  runPipeline(ctx, ctx.state, {
    after: (pass, state, step) => {
      for (const [name, holds] of Object.entries(invariants)) {
        if (!holds(state, pass)) throw new Error(`"${name}" no longer holds after step ${step}, the ${pass} pass`)
      }
    },
  })
  return ctx
}

/** A segment's fields that come from its plan or its drawn route, by the name `Pass.reads` and `Pass.writes` use. */
const planFields = ['start', 'end', 'run', 'late', 'around', 'slides']
const drawnFields = ['route', 'bend', 'band', 'track', 'start']
/** Segment's getters, and the field each reads. */
const derived = [
  ...['start', 'end', 'run', 'late', 'around', 'slides', 'route', 'bend', 'band', 'track'].map(field => [field, field]),
  ['plannedStart', 'start'],
]

/** Whether two field values are the same: points, pairs and routes compared number for number. */
function same(a, b) {
  if (a === b) return true
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((value, index) => same(value, b[index]))
  if (a && b && typeof a === 'object' && typeof b === 'object') return a.x === b.x && a.y === b.y
  return false
}

/** Every segment's plan and drawn fields now, copied, so a value changed in place still shows as written. */
const snapshot = ctx =>
  new Map(
    ctx.state
      .all()
      .map(segment => [
        segment,
        [
          ...planFields.map(field => [field, structuredClone(segment.plan[field])]),
          ...drawnFields.map(field => [`drawn.${field}`, structuredClone(segment.drawn?.[field])]),
        ],
      ]),
  )

/**
 * Watches every pass of every routing run while `work` runs: the fields each pass writes (a plan or drawn field it
 * left changed) and reads (through the segment's fields, `Segment.prototype`'s getters, which routing reads a plan or
 * drawn route through: see `wholeReads`), by pass. Every pass must also leave each segment drawn as its plan draws
 * (`routingChecks.drawn`).
 */
export async function auditPasses(work) {
  const {Segment} = await import('../dist/layout/routing/segment.js')
  const reads = {},
    writes = {}
  // The pass running now, whose reads the getters record.
  const running = {pass: undefined}
  const getters = derived.map(([getter, field]) => [getter, field, Object.getOwnPropertyDescriptor(Segment.prototype, getter)])
  for (const [getter, field, descriptor] of getters) {
    Object.defineProperty(Segment.prototype, getter, {
      ...descriptor,
      get() {
        if (running.pass) (reads[running.pass] ??= new Set()).add(field)
        return descriptor.get.call(this)
      },
    })
  }
  let before
  const observer = {
    before: (pass, ctx) => {
      running.pass = pass
      before = snapshot(ctx)
    },
    after: (pass, ctx) => {
      running.pass = undefined
      const after = snapshot(ctx)
      for (const [segment, fields] of before) {
        const now = new Map(after.get(segment))
        for (const [field, value] of fields) {
          if (!same(value, now.get(field))) (writes[pass] ??= new Set()).add(field.replace('drawn.', ''))
        }
      }
    },
  }
  routingChecks.observers.push(observer)
  routingChecks.drawn = true
  try {
    await work()
  } finally {
    routingChecks.observers.splice(routingChecks.observers.indexOf(observer), 1)
    routingChecks.drawn = false
    for (const [getter, , descriptor] of getters) Object.defineProperty(Segment.prototype, getter, descriptor)
  }
  return {reads, writes}
}

/**
 * Runs one pass on a state, as the pipeline does for the observers watching it (see `auditPasses`), then checks it left
 * no stale drawing when `routingChecks.drawn` is on.
 */
export function runPass(ctx, pass) {
  for (const observer of routingChecks.observers) observer.before?.(pass, ctx, -1)
  passes[pass].run(ctx, ctx.state)
  for (const observer of routingChecks.observers) observer.after?.(pass, ctx, -1)
  if (routingChecks.drawn) checkDrawn(pass, ctx)
}
