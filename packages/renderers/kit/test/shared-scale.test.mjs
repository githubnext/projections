import {test} from 'node:test'
import assert from 'node:assert/strict'
import {orderAttributes, scaleAttributes, sharedOrder, sharedScale} from '../dist/index.js'

const item = (id, lines) => ({id, data: {lines}})
const lines = entity => entity.data.lines
const rows = [
  {before: item('a', 10), after: item('a', 40)},
  {before: item('b', 30)},
  {after: item('c', 20)},
  {before: item('d', 5), after: item('d', 5)},
]

test('a shared scale takes its maximum over both revisions', () => {
  const {max, scale} = sharedScale(rows, lines)
  assert.equal(max, 40)
  assert.equal(scale(20), 0.5)
  assert.equal(scale(80), 1, 'clamped to the scale')
  assert.equal(sharedScale([], lines).scale(3), 0, 'an empty scale draws nothing')
  assert.deepEqual(scaleAttributes('lines'), {'data-projections-scale': 'lines'})
  assert.deepEqual(orderAttributes, {'data-projections-order': ''})
})

test('a shared order ranks by the larger revision, and a renamed item keeps its place among ties', () => {
  const order = sharedOrder(rows, lines)
  // a (40) before b (30, Before only) before c (20) before d (5), in either revision.
  assert.deepEqual(
    [item('d', 5), item('c', 20), item('a', 10), item('b', 30)].toSorted(order).map(entry => entry.id),
    ['a', 'b', 'c', 'd'],
  )
  assert.ok(sharedOrder(rows, lines, 'ascending')(item('d', 5), item('c', 20)) < 0, 'ascending puts the smaller first')
  // Equal ranks: `a` renamed `z` sorts by its row's After ID in both revisions, so it stays after `m`.
  const renamed = [
    {before: item('a', 1), after: item('z', 1)},
    {before: item('m', 1), after: item('m', 1)},
  ]
  const tied = sharedOrder(renamed, lines)
  assert.deepEqual(
    [item('a', 1), item('m', 1)].toSorted(tied).map(entry => entry.id),
    ['m', 'a'],
  )
  assert.deepEqual(
    [item('z', 1), item('m', 1)].toSorted(tied).map(entry => entry.id),
    ['m', 'z'],
  )
})
