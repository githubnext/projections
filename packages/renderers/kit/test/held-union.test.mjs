import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comparisonModel, createGraphTransition, scheduleSteps} from '../dist/index.js'
import {heldUnion} from '../dist/graph-transition/held-union.js'
import {heldSamples} from '../dist/graph-transition/held-crossings.js'
import {compare, entity, extraction, relationship} from './engine.mjs'

// The union a staged transition holds between its first and last steps never moves a card one way that the last step
// moves back.

/** A workspace that swaps one dependency for another and keeps two, beside another workspace that changes nothing. */
async function swap(orientation) {
  const side = packages =>
    extraction(
      'graph/v0',
      [entity('web', 'workspace'), entity('api', 'workspace'), ...packages.map(id => entity(id)), entity('lodash')],
      [...packages.map(id => relationship(`web-${id}`, 'web', id)), relationship('api-lodash', 'api', 'lodash')],
    )
  const before = side(['moment', 'query', 'zod']),
    after = side(['sonner', 'query', 'zod'])
  const model = comparisonModel(before, after, await compare(before, after))
  return createGraphTransition(model, scheduleSteps(model), {orientation})
}

for (const orientation of ['horizontal', 'vertical']) {
  test(`no card a ${orientation} transition keeps moves one way and then back`, async () => {
    const transition = await swap(orientation)
    const web = frame => frame.nodes.find(node => node.id === 'web')
    // The union, which the diff draws, places the workspace beside the dependency arriving, where neither revision does:
    // this is the case.
    const ends = web(transition(0)),
      union = web(transition.diff)
    assert.deepEqual([ends.x, ends.y], [web(transition(1)).x, web(transition(1)).y])
    assert.notDeepEqual([union.x, union.y], [ends.x, ends.y])
    const paths = new Map()
    for (let index = 0; index <= 200; index += 1) {
      for (const node of transition(index / 200).nodes) paths.set(node.id, [...(paths.get(node.id) ?? []), node])
    }
    for (const [id, path] of paths) {
      for (const axis of ['x', 'y']) {
        const travel = path.slice(1).reduce((sum, node, index) => sum + Math.abs(node[axis] - path[index][axis]), 0)
        const net = Math.abs(path.at(-1)[axis] - path[0][axis])
        assert.ok(travel <= net + 0.5, `${id} travels ${travel} along ${axis} for a net ${net}`)
      }
    }
  })
}

const layout = (points, sizes = new Map()) => ({
  points: new Map(Object.entries(points)),
  sizes: new Map(Object.keys(points).map(id => [id, sizes.get(id) ?? {width: 50, height: 50}])),
  groups: new Map(),
  blocks: new Map(),
  routes: new Map(),
})

test('the held union keeps a card between its ends, unless it would land on another card', () => {
  const before = layout({card: {x: 0, y: 100}}),
    after = layout({card: {x: 0, y: 100}})
  const union = layout({card: {x: 0, y: 0}, other: {x: 200, y: 0}})
  const held = heldUnion(union, before, after)
  assert.deepEqual(held.points.get('card'), {x: 0, y: 100})
  assert.deepEqual(union.points.get('card'), {x: 0, y: 0}, 'the union itself, which the diff draws, is unchanged')
  const crowded = layout({card: {x: 0, y: 0}, other: {x: 0, y: 100}})
  assert.equal(heldUnion(crowded, before, after), crowded)
})

test('the held union is read across each move into and out of it, however short, and once while it holds', () => {
  const [before, held, after] = [layout({}), layout({}), layout({})]
  // A hundred steps: the first move and the last are each a few thousandths of the timeline.
  const moves = [
    {time: 0.16, radius: 0.00229},
    {time: 0.5, radius: 0.00229},
    {time: 0.84, radius: 0.00229},
  ]
  const samples = heldSamples([before, held, held, after], moves, held)
  for (const move of [moves[0], moves[2]]) {
    const inside = samples.filter(value => value >= move.time - move.radius - 1e-9 && value <= move.time + move.radius + 1e-9)
    assert.ok(inside.length > 10, `${inside.length} samples in the move at ${move.time}`)
    assert.ok(
      inside.some(value => Math.abs(value - (move.time - move.radius)) < 1e-9),
      'its start',
    )
    assert.ok(
      inside.some(value => Math.abs(value - (move.time + move.radius)) < 1e-9),
      'its end',
    )
  }
  assert.ok(samples.includes(0.5), 'once while it holds')
})
