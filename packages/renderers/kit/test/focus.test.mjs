import {test} from 'node:test'
import assert from 'node:assert/strict'
import {focusArea} from '../dist/graph-canvas/focus.js'

// A dependency path laid out left to right, root to the added package `new`, which depends on `leaf`: the Changes scope
// shows the whole path as the context that pulls the change in.
const path = ['root', 'a', 'b', 'c', 'd', 'parent', 'new', 'leaf']
const node = (id, index) => ({id, x: index * 200, y: 0, width: 120, height: 40})
const link = (from, to, status = 'unchanged') => ({
  id: `${from}>${to}`,
  fromId: from,
  toId: to,
  status,
  points: [
    {x: path.indexOf(from) * 200 + 60, y: 0},
    {x: path.indexOf(to) * 200 - 60, y: 0},
  ],
})
const frame = {
  nodes: path.map(node),
  edges: [...path.slice(1).map((to, index) => link(path[index], to, to === 'new' ? 'added' : 'unchanged'))],
}
const transition = Object.assign(() => frame, {diff: frame})
const model = {mode: 'comparison', entities: path.map(id => ({id, status: id === 'new' ? 'added' : 'unchanged'}))}
const shown = new Set([...path, ...frame.edges.map(edge => edge.id)])
const framed = area => area && area.cards.map(card => path[(card.x + card.width / 2) / 200]).toSorted()

test('--focus changes under a wide Changes scope frames the changes and one neighbour, not the whole path', () => {
  const area = focusArea(transition, true, model, {on: 'changes'}, shown)
  assert.deepEqual(framed(area), ['leaf', 'new', 'parent'])
  // Hugging the area, an image is as wide as the change and its neighbours, not the path from the root.
  assert.ok(area.box.x > node('d', path.indexOf('d')).x + 60, 'the path before the change is left out')
  assert.ok(area.box.x + area.box.width >= node('leaf', path.indexOf('leaf')).x + 60, 'the change and its dependency are framed')
  assert.equal(area.drawn.length, path.length, 'every drawn card still bounds where the view may stop')
})

test('only scope context is a neighbour: a card the scope leaves out is not framed', () => {
  const area = focusArea(transition, true, model, {on: 'changes'}, new Set(['new', 'parent', 'parent>new']))
  assert.deepEqual(framed(area), ['new', 'parent'])
})

test('without a scope, and for other focus requests, framing is unchanged', () => {
  assert.deepEqual(framed(focusArea(transition, true, model, {on: 'changes'})), ['new', 'parent'], 'a changed relationship brings its ends')
  assert.deepEqual(framed(focusArea(transition, true, model, undefined)), ['new', 'parent'])
  assert.equal(focusArea(transition, true, model, {on: 'all'}, shown), undefined)
  assert.equal(focusArea(transition, false, model, undefined, shown), undefined)
  assert.deepEqual(framed(focusArea(transition, true, model, {id: 'b'}, shown)), ['a', 'b', 'c'])
})
