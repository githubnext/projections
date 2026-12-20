import {test} from 'node:test'
import assert from 'node:assert/strict'
import {routeEdges} from '../dist/layout/routing.js'
import {routingContext, routingGeometry} from '../dist/layout/routing/context.js'
import {passes, pipeline, routingTrace, runPipeline} from '../dist/layout/routing/pipeline.js'
import {routingInput} from './routing-states.mjs'

// Two cards side by side, both related to a card below and between them: two routes converging on one card.
function converging() {
  const boxes = new Map([
    ['a', {x: 0, y: 0, width: 100, height: 40}],
    ['b', {x: 300, y: 0, width: 100, height: 40}],
    ['c', {x: 150, y: 200, width: 100, height: 40}],
  ])
  const edges = [
    {id: 'e1', from: 'a', to: 'c', kind: 'uses'},
    {id: 'e2', from: 'b', to: 'c', kind: 'uses'},
  ]
  return {
    edges,
    parts: new Map(edges.map(edge => [edge.id, [edge.id]])),
    ends: new Map(edges.map(edge => [edge.id, {from: edge.from, to: edge.to}])),
    polylines: new Map(edges.map(edge => [edge.id, [boxes.get(edge.from), boxes.get(edge.to)].map(({x, y}) => ({x, y}))])),
    boxes,
    cards: new Set(boxes.keys()),
    direction: 'DOWN',
    gap: 64.5,
  }
}

test('the pipeline runs every pass, and the trace names each in order with the routes it changed', () => {
  const named = new Set(pipeline.flatMap(step => ('pass' in step ? [step.pass] : [])))
  assert.deepEqual([...named].toSorted(), Object.keys(passes).toSorted())
  routingTrace.enabled = true
  routingTrace.log = []
  try {
    routeEdges(converging())
    assert.deepEqual(
      routingTrace.log.map(entry => entry.pass),
      pipeline.flatMap(step => ('pass' in step ? [step.pass] : [])),
    )
    assert.deepEqual(routingTrace.log.find(entry => entry.pass === 'build')?.changed, ['e1', 'e2'])
  } finally {
    routingTrace.enabled = false
    routingTrace.log = []
  }
})

test('a pipeline stops at the checkpoint it is told to, and calls back after each pass before it', () => {
  const seen = []
  const ctx = routingContext(converging())
  const {stopped} = runPipeline(ctx, ctx.state, {
    stop: checkpoint => checkpoint === 'widest',
    after: pass => seen.push(pass),
  })
  assert.equal(stopped, 'widest')
  assert.deepEqual(seen, ['ports', 'build', 'separate'])
})

test('each pass polishes within a budget of its own: one that overspends never starves the next', async () => {
  const polishing = {}
  const ctx = routingContext(converging())
  runPipeline(ctx, ctx.state, {
    after: (pass, {state}) => {
      polishing[pass] ??= state.polishing()
      // The build pass spends far past every budget routing once shared.
      if (pass === 'build') state.meter.walked += 1e12
    },
  })
  assert.equal(polishing.build, true)
  assert.equal(polishing.untangle, true)
  assert.equal(polishing.unhide, true)
})

test('the passes’ budgets, each counted for every run, come to the budget routing has outside the pipeline', async () => {
  const {passPolishSamples, routePolishSamples} = await import('../dist/constants.js')
  const total = pipeline.reduce((sum, step) => sum + ('pass' in step ? passPolishSamples[step.pass] : 0), 0)
  assert.equal(total, routePolishSamples)
})

test('a pass that spends its budget stops polishing, is reported, and the next pass starts with a budget of its own', async () => {
  const {routingWork} = await import('../dist/layout/routing-work.js')
  const build = passes.build
  const seen = {}
  // The build pass spends past its budget before it builds, as a pass around a large hub would part way through.
  passes.build = {
    ...build,
    run: (geometry, state) => {
      state.meter.walked += build.budget
      seen.buildPolishing = state.polishing()
      return build.run(geometry, state)
    },
  }
  const before = routingWork.exhausted.build
  routingTrace.enabled = true
  routingTrace.log = []
  try {
    const ctx = routingContext(converging())
    runPipeline(ctx, ctx.state, {after: (pass, {state}) => (seen[pass] ??= state.polishing())})
    assert.equal(seen.buildPolishing, false)
    assert.equal(routingTrace.log.find(entry => entry.pass === 'build')?.exhausted, true)
    assert.equal(routingWork.exhausted.build - before, 1)
    assert.equal(routingTrace.log.find(entry => entry.pass === 'separate')?.exhausted, false)
    assert.equal(seen.separate, true)
  } finally {
    passes.build = build
    routingTrace.enabled = false
    routingTrace.log = []
  }
})

test('routing’s geometry is frozen: the geometry, its input and every card’s box', () => {
  const input = converging()
  const geometry = routingGeometry(input)
  assert.ok(Object.isFrozen(geometry) && Object.isFrozen(geometry.input) && Object.isFrozen(geometry.box('a')))
  // The caller's boxes are copied, not frozen in place.
  assert.ok(!Object.isFrozen(input.boxes.get('a')))
  assert.throws(() => {
    geometry.box('a').x = 300
  }, TypeError)
})

test('each routing run counts its crossing work on its own meter, added to the aggregate once it ends', async () => {
  const {crossingWork} = await import('../dist/routes/crossing-work.js')
  const before = crossingWork.walked
  // Routes from four cards crossing on their way into two.
  const crossing = () =>
    routingContext(
      routingInput(
        {
          a: [-300, 0, 100, 40],
          b: [-100, 0, 100, 40],
          c: [100, 0, 100, 40],
          d: [300, 0, 100, 40],
          t: [200, 300, 200, 40],
          u: [-200, 300, 200, 40],
        },
        [
          ['a', 't'],
          ['b', 't'],
          ['c', 'u'],
          ['d', 'u'],
          ['a', 'u'],
          ['d', 't'],
        ],
      ),
    )
  const first = crossing(),
    second = crossing()
  runPipeline(first, first.state, {after: () => assert.equal(crossingWork.walked, before, 'added only once the run ends')})
  assert.ok(first.state.meter.walked > 0)
  assert.equal(second.state.meter.walked, 0)
  assert.equal(crossingWork.walked - before, first.state.meter.walked)
})
