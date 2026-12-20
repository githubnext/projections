import {test} from 'node:test'
import assert from 'node:assert/strict'
import {build} from '../dist/layout/routing/build.js'
import {replan} from '../dist/layout/routing/segment.js'
import {trial} from '../dist/layout/routing/trial.js'
import {routingInput, segmentOf, stateBefore} from './routing-states.mjs'

/** One route turning in a roomy gap, built: its plan and drawing to try moves on. */
function routed() {
  const ctx = stateBefore(routingInput({a: [0, 0, 100, 40], t: [150, 300, 100, 40]}, [['a', 't']]), 'separate')
  return {ctx, segment: segmentOf(ctx, 'e0')}
}

const move = (ctx, segment) => () => {
  replan(segment, {run: 80})
  build(ctx, segment)
}

test('a trial that passes keeps its move', () => {
  const {ctx, segment} = routed()
  assert.equal(
    trial(ctx, [segment], move(ctx, segment), () => true),
    true,
  )
  assert.equal(segment.run, 80)
})

test('a trial that fails puts the plan back and draws the route again from it', () => {
  const {ctx, segment} = routed()
  const [plan, route] = [segment.plan, segment.route]
  const asked = {times: 0}
  const accept = () => {
    asked.times++
    return false
  }
  assert.equal(trial(ctx, [segment], move(ctx, segment), accept), false)
  assert.equal(segment.plan, plan)
  assert.deepEqual(segment.route, route)
  assert.notEqual(segment.route, route, 'drawn again')
  // An attempt that finds nothing to keep is undone without asking.
  assert.equal(asked.times, 1)
  assert.equal(
    trial(ctx, [segment], () => false, accept),
    false,
  )
  assert.equal(asked.times, 1)
})

test('a trial undone by restoring puts back the drawing and corridor it had, drawing nothing', () => {
  const {ctx, segment} = routed()
  const [plan, drawn] = [segment.plan, segment.drawn]
  const corridor = {memo: 'before', route: undefined}
  ctx.state.corridors.set(segment, corridor)
  const kept = trial(
    ctx,
    [segment],
    () => {
      ctx.state.corridors.delete(segment)
      move(ctx, segment)()
    },
    () => false,
    'restore',
  )
  assert.equal(kept, false)
  assert.equal(segment.plan, plan)
  assert.equal(segment.drawn, drawn)
  assert.equal(ctx.state.corridors.get(segment), corridor)
})
