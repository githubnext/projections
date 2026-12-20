import {test} from 'node:test'
import assert from 'node:assert/strict'
import {build} from '../dist/layout/routing/build.js'
import {passes} from '../dist/layout/routing/pipeline.js'
import {runAt} from '../dist/layout/routing/runs.js'
import {replan} from '../dist/layout/routing/segment.js'
import {courseIndex} from '../dist/routes/courses.js'
import {routesCross} from '../dist/routes/crossings-public.js'
import {trackSpacing} from '../dist/index.js'
import {explorePasses, routingInput, segmentOf, stateBefore} from './routing-states.mjs'

// Each pass on a small hand-built state: the state routing reaches before it (`stateBefore`), changed by hand where a
// case needs it, then the pass alone.

/** Whether two segments' routes cross, away from their ports. */
const cross = (a, b) => routesCross(a.route, b.route, [a.end, b.end])

/** How many routes drawn differently from `segment` it runs along (see `courseIndex`). */
function hiding(segment, others) {
  const index = courseIndex(other => other.bundle ?? '')
  for (const other of [segment, ...others]) index.set(other, other.route)
  return index.along(segment).length
}

test('ports: routes into one card enter it spread over its in face, in the order they leave their sources', () => {
  const ctx = stateBefore(
    routingInput({a: [-200, 0, 100, 40], b: [0, 0, 100, 40], c: [200, 0, 100, 40], t: [0, 200, 160, 40]}, [
      ['c', 't'],
      ['a', 't'],
      ['b', 't'],
    ]),
    'ports',
  )
  passes.ports.run(ctx, ctx.state)
  const ends = ['e1', 'e2', 'e0'].map(id => segmentOf(ctx, id).end)
  assert.deepEqual(
    ends.map(end => end.x),
    [-40, 0, 40],
  )
  assert.ok(ends.every(end => end.y === 180))
})

test('build: one S where the way is clear; past a card in the way, a route clear of it', () => {
  const clear = stateBefore(routingInput({a: [0, 0, 100, 40], t: [150, 200, 100, 40]}, [['a', 't']]), 'build')
  passes.build.run(clear, clear.state)
  const direct = segmentOf(clear, 'e0')
  assert.ok(direct.band, 'a direct S')
  assert.deepEqual([direct.route[0], direct.route.at(-1)], [direct.start, direct.end])

  const blocked = stateBefore(routingInput({a: [0, 0, 100, 40], m: [0, 150, 300, 40], t: [0, 300, 100, 40]}, [['a', 't']]), 'build')
  passes.build.run(blocked, blocked.state)
  const around = segmentOf(blocked, 'e0')
  assert.equal(around.band, undefined)
  assert.ok(blocked.clear(around.route, ['a', 't']))
})

test('separate: runs sharing a gap take tracks apart, and a gap too short for them says how much it must grow', () => {
  const cards = (height = 200) => ({a: [-100, 0, 100, 40], b: [100, 0, 100, 40], ta: [250, height, 100, 40], tb: [-250, height, 100, 40]})
  const edges = [
    ['a', 'ta'],
    ['b', 'tb'],
  ]
  const roomy = stateBefore(routingInput(cards(), edges), 'separate')
  const [a, b] = [segmentOf(roomy, 'e0'), segmentOf(roomy, 'e1')]
  assert.equal(runAt(roomy, a), runAt(roomy, b), 'on one another before')
  passes.separate.run(roomy, roomy.state)
  assert.equal(Math.abs(runAt(roomy, a) - runAt(roomy, b)), trackSpacing)
  assert.equal(roomy.state.crowding, 0)

  const short = stateBefore(routingInput(cards(105), edges), 'separate')
  passes.separate.run(short, short.state)
  assert.equal(short.state.crowding, trackSpacing)
})

test('untangle: two routes into one card that cross no longer do', () => {
  const ctx = stateBefore(
    routingInput({a: [-200, 0, 100, 40], b: [200, 0, 100, 40], t: [0, 300, 200, 40]}, [
      ['a', 't'],
      ['b', 't'],
    ]),
    'untangle',
  )
  const [a, b] = [segmentOf(ctx, 'e0'), segmentOf(ctx, 'e1')]
  // Their ports traded, so each route reaches across the other's.
  const [left, right] = [a.end, b.end]
  replan(a, {end: right})
  replan(b, {end: left})
  build(ctx, a)
  build(ctx, b)
  assert.ok(cross(a, b))
  passes.untangle.run(ctx, ctx.state)
  assert.ok(!cross(a, b))
})

test('trunks: two direct routes into one card that cross trade runs', () => {
  const ctx = stateBefore(
    routingInput({a: [-300, 0, 100, 40], b: [-100, 0, 100, 40], t: [200, 400, 200, 40]}, [
      ['a', 't'],
      ['b', 't'],
    ]),
    'trunks',
  )
  const [a, b] = [segmentOf(ctx, 'e0'), segmentOf(ctx, 'e1')]
  // The farther route turning first runs across the nearer one's first leg.
  replan(a, {run: 60})
  replan(b, {run: 250})
  build(ctx, a)
  build(ctx, b)
  assert.ok(cross(a, b))
  passes.trunks.run(ctx, ctx.state)
  assert.ok(!cross(a, b))
  assert.ok(runAt(ctx, a) > runAt(ctx, b), 'the farther route turns last')
})

test('unhide: of two routes drawn differently on one course, one moves off it', () => {
  const ctx = stateBefore(
    routingInput({a: [-100, 0, 100, 40], b: [60, 0, 100, 40], ta: [300, 300, 100, 40], tb: [460, 300, 100, 40]}, [
      ['a', 'ta', 'removed'],
      ['b', 'tb', 'added'],
    ]),
    'unhide',
  )
  const [a, b] = [segmentOf(ctx, 'e0'), segmentOf(ctx, 'e1')]
  for (const segment of [a, b]) {
    replan(segment, {run: 125.5})
    build(ctx, segment)
  }
  assert.equal(hiding(a, [b]), 1)
  passes.unhide.run(ctx, ctx.state)
  assert.equal(hiding(a, [b]), 0)
})

test('corridors: a route not through a corridor stays as it is', () => {
  const ctx = stateBefore(routingInput({a: [0, 0, 100, 40], t: [150, 200, 100, 40]}, [['a', 't']]), 'corridors')
  const route = segmentOf(ctx, 'e0').route
  passes.corridors.run(ctx, ctx.state)
  assert.equal(segmentOf(ctx, 'e0').route, route)
})

/** Invariants every pass keeps, checked after each (see `explorePasses`). */
const invariants = {
  'every route is drawn at finite points': ctx =>
    ctx.state.all().every(segment => !segment.route || segment.route.every(point => Number.isFinite(point.x) && Number.isFinite(point.y))),
  'a direct S keeps clear of every card but its own': ctx =>
    ctx.state.all().every(segment => !segment.band || ctx.clear(segment.route, [segment.from, segment.to])),
  'a direct S runs from its port to its target’s': ctx =>
    ctx.state.all().every(segment => !segment.band || (segment.route[0] === segment.start && segment.route.at(-1) === segment.end)),
}

test('every pass keeps the invariants, on graphs that exercise them all', () => {
  const graphs = [
    routingInput({a: [-200, 0, 100, 40], b: [200, 0, 100, 40], m: [0, 150, 120, 40], t: [0, 300, 200, 40]}, [
      ['a', 't'],
      ['b', 't'],
      ['a', 'm'],
    ]),
    routingInput({a: [-100, 0, 100, 40], b: [100, 0, 100, 40], ta: [250, 105, 100, 40], tb: [-250, 105, 100, 40]}, [
      ['a', 'ta', 'removed'],
      ['b', 'tb', 'added'],
    ]),
  ]
  for (const input of graphs) explorePasses(input, invariants)
})

test('an invariant a pass breaks is reported with the pass that broke it', () => {
  const input = routingInput({a: [-100, 0, 100, 40], b: [100, 0, 100, 40], ta: [250, 200, 100, 40], tb: [-250, 200, 100, 40]}, [
    ['a', 'ta'],
    ['b', 'tb'],
  ])
  assert.throws(() => explorePasses(input, {'no run is moved': ctx => ctx.state.all().every(segment => segment.run === undefined)}), {
    message: '"no run is moved" no longer holds after step 2, the separate pass',
  })
})
