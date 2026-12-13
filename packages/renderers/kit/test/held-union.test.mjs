import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comparisonModel, createGraphTransition, scheduleSteps} from '../dist/index.js'
import {heldUnion} from '../dist/graph-transition/held-union.js'
import {heldCrossings, heldRoutesCross, heldRoutesOverlap, heldSamples} from '../dist/graph-transition/held-crossings.js'
import {sampleSpline} from '../dist/splines.js'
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
  shared: new Set(),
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

test('the held union is read across each move into and out of it, however short', () => {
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
  assert.ok(!samples.includes(0.5), 'not while it holds still, which is checked whatever shows when')
})

test('a kept card whose route would cross a card in the held union is found, whenever either shows', () => {
  const held = {
    ...layout({kept: {x: 0, y: 0}, target: {x: 300, y: 0}, between: {x: 150, y: 0}}),
    routes: new Map([
      [
        'link',
        [
          {x: 25, y: 0},
          {x: 125, y: 0},
          {x: 175, y: 0},
          {x: 275, y: 0},
        ],
      ],
    ]),
  }
  const ends = new Map([['link', {from: 'kept', to: 'target'}]])
  assert.deepEqual([...heldRoutesCross(held, new Set(['kept']), ends)], ['kept'])
  assert.deepEqual([...heldRoutesCross(held, new Set(['between']), ends)], ['between'])
  assert.deepEqual([...heldRoutesCross(held, new Set(['target']), new Map())], [])
})

test('a kept card whose own route back to it bends through it is found', () => {
  // A back edge from `kept`, leaving its right face and coming round through its middle.
  const back = [
    {x: 25, y: 0},
    {x: 60, y: 0},
    {x: 60, y: 40},
    {x: 0, y: 40},
    {x: -20, y: 30},
    {x: -10, y: 10},
    {x: 0, y: 0},
  ]
  const held = {...layout({kept: {x: 0, y: 0}, target: {x: 300, y: 0}}), routes: new Map([['back', back]])}
  assert.deepEqual([...heldRoutesCross(held, new Set(['kept']), new Map([['back', {from: 'kept', to: 'target'}]]))], ['kept'])
})

test('a card that sweeps past a route between two frames of a move is still found', () => {
  // A 50-unit card moving 1,000 units across a route that stands still: at a fixed dozen frames it is never on it.
  const [before, held] = [layout({card: {x: 0, y: 1040}}), layout({card: {x: 0, y: 40}})]
  const route = [
    {x: -100, y: 1000},
    {x: -30, y: 1000},
    {x: 30, y: 1000},
    {x: 100, y: 1000},
  ]
  const frame = progress => ({
    nodes: [{id: 'card', x: 0, y: 1040 - 1000 * progress, width: 50, height: 50, opacity: 1, group: false}],
    edges: [{key: 'line', fromId: 'a', toId: 'b', opacity: 1, containment: false, points: route}],
  })
  const samples = heldSamples([before, held], [{time: 0.5, radius: 0.5}], held)
  assert.deepEqual([...heldCrossings(frame, new Set(['card']), samples)], ['card'])
})

test('a move too long to read closely enough holds no union at all', () => {
  const [before, held] = [layout({card: {x: 0, y: 0}}), layout({card: {x: 0, y: 4000}})]
  assert.equal(heldSamples([before, held], [{time: 0.5, radius: 0.5}], held), undefined)
})

test('a kept card whose route would run along one drawn differently is found; one drawn alike may share its course', () => {
  const line = y => [
    {x: 0, y},
    {x: 40, y},
    {x: 80, y},
    {x: 120, y},
  ]
  const held = {
    ...layout({kept: {x: -50, y: 0}, other: {x: -50, y: 100}}),
    routes: new Map([
      ['kept-link', line(0)],
      ['other-link', line(1)],
    ]),
  }
  const ends = new Map([
    ['kept-link', {from: 'kept', to: 'x'}],
    ['other-link', {from: 'other', to: 'y'}],
  ])
  const looks = other =>
    new Map([
      ['kept-link', 'added'],
      ['other-link', other],
    ])
  assert.deepEqual([...heldRoutesOverlap(held, new Set(['kept']), ends, looks('removed'))], ['kept'])
  assert.deepEqual([...heldRoutesOverlap(held, new Set(['kept']), ends, looks('added'))], [])
  const apart = {
    ...held,
    routes: new Map([
      ['kept-link', line(0)],
      ['other-link', line(30)],
    ]),
  }
  assert.deepEqual([...heldRoutesOverlap(apart, new Set(['kept']), ends, looks('removed'))], [])
  // Two routes each touching it for less than the run, one after the other: neither runs along it.
  const short = (from, to) => [
    {x: from, y: 1},
    {x: from + (to - from) / 3, y: 1},
    {x: from + ((to - from) * 2) / 3, y: 1},
    {x: to, y: 1},
  ]
  const brief = {
    ...held,
    routes: new Map([
      ['kept-link', line(0)],
      ['first', short(0, 6)],
      ['second', short(6, 12)],
    ]),
  }
  const briefEnds = new Map([...ends, ['first', {from: 'a', to: 'b'}], ['second', {from: 'c', to: 'd'}]])
  const briefLooks = new Map([
    ['kept-link', 'added'],
    ['first', 'removed'],
    ['second', 'unchanged'],
  ])
  assert.deepEqual([...heldRoutesOverlap(brief, new Set(['kept']), briefEnds, briefLooks)], [])
})

test('an end of a route through a shared-prerequisite junction stays where the union puts it', () => {
  const before = layout({card: {x: 0, y: 100}, next: {x: 300, y: 100}}),
    after = layout({card: {x: 0, y: 100}, next: {x: 300, y: 100}})
  const union = {...layout({card: {x: 0, y: 0}, next: {x: 300, y: 100}}), shared: new Set(['link'])}
  assert.equal(heldUnion(union, before, after, new Map([['link', {from: 'card', to: 'next'}]])), union)
})

for (const orientation of ['horizontal', 'vertical']) {
  test(`with the addition before the removal, a ${orientation} transition draws no relationship through a card`, async () => {
    const side = packages =>
      extraction(
        'graph/v0',
        [entity('web', 'workspace'), entity('api', 'workspace'), ...packages.map(id => entity(id)), entity('lodash')],
        [...packages.map(id => relationship(`web-${id}`, 'web', id)), relationship('api-lodash', 'api', 'lodash')],
      )
    const before = side(['moment', 'query', 'zod']),
      after = side(['sonner', 'query', 'zod'])
    const model = comparisonModel(before, after, await compare(before, after))
    // The steps in the other order, timed in that order: the addition comes first.
    const steps = model.steps.toReversed().map((step, index) => ({...step, index}))
    const schedule = scheduleSteps({...model, steps})
    const at = kind => schedule.find(step => step.kind === kind).time
    assert.ok(at('add') < at('remove'), `the addition at ${at('add')}, the removal at ${at('remove')}`)
    const transition = await createGraphTransition({...model, steps}, schedule, {orientation})
    const web = []
    for (let index = 0; index <= 400; index += 1) {
      const frame = transition(index / 400)
      web.push(frame.nodes.find(node => node.id === 'web'))
      const cards = frame.nodes.filter(node => !node.group && node.opacity > 0.5)
      for (const edge of frame.edges.filter(each => !each.containment && each.opacity > 0.5)) {
        const points = sampleSpline(edge.points, 3)
        for (const card of cards.filter(each => each.id !== edge.fromId && each.id !== edge.toId)) {
          const crosses = points.some(
            point => Math.abs(point.x - card.x) < card.width / 2 - 2 && Math.abs(point.y - card.y) < card.height / 2 - 2,
          )
          assert.ok(!crosses, `${edge.key} through ${card.id} at ${index / 400}`)
        }
      }
    }
    // Nor, in this order, does the workspace move one way and back.
    for (const axis of ['x', 'y']) {
      const travel = web.slice(1).reduce((sum, node, index) => sum + Math.abs(node[axis] - web[index][axis]), 0)
      assert.ok(travel <= Math.abs(web.at(-1)[axis] - web[0][axis]) + 0.5, `web travels ${travel} along ${axis}`)
    }
  })
}
