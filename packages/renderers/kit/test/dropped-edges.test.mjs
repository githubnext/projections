import {test} from 'node:test'
import assert from 'node:assert/strict'

const {droppedEdges} = await import('../browser/invariants/scrub.ts')

// A card between a relationship's two ends, which run from above it to below it.
const card = {id: 'between', left: 100, top: 100, right: 200, bottom: 150}
const down = x => [0, 50, 100, 125, 150, 200, 250].map(y => ({x, y}))
const edge = (course, opacity = 1) => ({id: 'a>b', from: 'a', to: 'b', opacity, course})
const scrub = (before, after) => [
  {progress: 0, edges: [edge(before)], cardBoxes: [card]},
  {progress: 0.5, edges: [edge(after, 0)]},
  {progress: 1, edges: [edge(after)], cardBoxes: [card]},
]

test('a relationship whose two routes pass a card on opposite sides may fade (decision 0054)', () => {
  assert.deepEqual(droppedEdges(scrub(down(80), down(220))), [])
})

test('a relationship that fades between routes on one side of a card, or that only nears it, still fails', () => {
  assert.equal(droppedEdges(scrub(down(80), down(60))).length, 1)
  // Ends level with the card on its right: the route never passes it end to end.
  const beside = [130, 135, 140].map(y => ({x: 220, y}))
  assert.equal(droppedEdges(scrub(down(80), beside)).length, 1)
})

test("a sparse course is judged where it crosses the card's span, not only at its points", () => {
  // Two points each: down the card's left, then cutting diagonally through the card with no point level with it.
  const sparseLeft = [
    {x: 80, y: 0},
    {x: 80, y: 250},
  ]
  const through = [
    {x: 220, y: 0},
    {x: 80, y: 250},
  ]
  assert.deepEqual(droppedEdges(scrub(sparseLeft, down(220))), [])
  assert.equal(droppedEdges(scrub(down(220), through)).length, 1)
})

test('a known fade the rule covers must come off the list', () => {
  const [failure] = droppedEdges(scrub(down(80), down(220)), {'a>b': 'listed'})
  assert.match(failure ?? '', /opposite sides/u)
})

test('a drop is judged by the layouts held either side of it, not only the ends of the animation', () => {
  // The route passes the card on the left at both ends, and on the right where the renderer holds half way.
  const frames = [
    {progress: 0, edges: [edge(down(80))], cardBoxes: [card]},
    {progress: 0.5, edges: [edge(down(220))], cardBoxes: [card]},
    {progress: 0.75, edges: [edge(down(80), 0)]},
    {progress: 1, edges: [edge(down(80))], cardBoxes: [card]},
  ]
  assert.deepEqual(droppedEdges(frames), [])
})
