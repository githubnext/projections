import assert from 'node:assert/strict'
import test from 'node:test'

const {stackingFailures} = await import('../browser/invariants/stacking.ts')

/** A card `size` px square at `x`, `y`, painted `order`th. */
const card = (id, x, y, order, size = 10) => ({id, order, box: {left: x, top: y, right: x + size, bottom: y + size}})
/** The frames at either end are at rest; those between are one move. */
const ends = (frame, index, frames) => index === 0 || index === frames.length - 1

/** `mover` slides from x 0 to 40 across a card resting at x 20, painted `order` against its 1. */
const passing = order =>
  [0, 10, 20, 30, 40].map((x, index) => ({progress: index / 4, cards: [card('mover', x, 0, order), card('resting', 20, 0, 1)]}))

test('a moving card drawn over the card it crosses passes; drawn under it, it fails', () => {
  const over = passing(2)
  assert.deepEqual(
    stackingFailures(over, (frame, index) => ends(frame, index, over)),
    [],
  )
  const under = passing(0)
  assert.deepEqual(
    stackingFailures(under, (frame, index) => ends(frame, index, under)),
    ['0.5: resting is drawn over mover without moving'],
  )
})

test('cards that overlap at rest fail, and so do two that overlap while neither moves', () => {
  const frames = [0, 0.5, 1].map(progress => ({progress, cards: [card('a', 0, 0, 0), card('b', 5, 0, 1)]}))
  assert.deepEqual(
    stackingFailures(frames, (frame, index) => ends(frame, index, frames)),
    ['0: cards overlap at rest: a / b', '0.5: b is drawn over a without moving', '1: cards overlap at rest: a / b'],
  )
})

test('a card that grows in place is not moving', () => {
  const frames = [10, 20, 10].map((size, index) => ({
    progress: index / 2,
    cards: [card('growing', 0, 0, 1, size), card('neighbor', 12, 0, 0)],
  }))
  assert.deepEqual(
    stackingFailures(frames, (frame, index) => ends(frame, index, frames)),
    ['0.5: growing is drawn over neighbor without moving'],
  )
})

test('two moving cards keep their stacking order for the whole move', () => {
  // Both cross, `a` left to right and `b` right to left, and swap which is on top halfway.
  const frames = [0, 15, 18, 22, 25, 40].map((x, index) => ({
    progress: index / 5,
    label: `step ${index}`,
    cards: [card('a', x, 0, index < 3 ? 1 : 0), card('b', 40 - x, 0, index < 3 ? 0 : 1)],
  }))
  assert.deepEqual(
    stackingFailures(frames, (frame, index) => ends(frame, index, frames)),
    ['step 3: a and b change places on top mid-move'],
  )
})

test('a card opening out of a fold is exempt, and only it', () => {
  const frames = [0, 0.5, 1].map(progress => ({
    progress,
    cards: [card('resting', 0, 0, 1), {...card('opening', 5, 0, 0), foldTravel: progress === 0.5}],
  }))
  assert.deepEqual(
    stackingFailures(frames, (frame, index) => index !== 1),
    ['0: cards overlap at rest: opening / resting', '1: cards overlap at rest: opening / resting'],
  )
})

test('two moving cards that swap places on top before they meet fail, and cards are told apart by key', () => {
  // `a` and `b` move down side by side, never overlapping, and swap places on top halfway.
  const frames = [0, 10, 20, 30].map((y, index) => ({
    progress: index / 3,
    cards: [
      {...card('', 0, y, index < 2 ? 1 : 0), key: 'synthetic a'},
      {...card('', 20, y, index < 2 ? 0 : 1), key: 'synthetic b'},
    ],
  }))
  assert.deepEqual(
    stackingFailures(frames, (frame, index) => ends(frame, index, frames)),
    ['0.6666666666666666:  and  change places on top mid-move'],
  )
})

test('a moving card is drawn over the cards that stay, after its lines and before their ends on it', async () => {
  const {stackedLayers} = await import('../dist/react/graph-canvas/moving-cards.js')
  const cards = ['still', 'lower', 'upper'].map(id => ({id}))
  const link = (fromId, toId) => ({edge: {fromId, toId}})
  const links = [link('still', 'lower'), link('lower', 'upper'), link('still', 'still')]
  const name = layer => {
    if (layer.kind === 'link') return `${layer.link.edge.fromId}→${layer.link.edge.toId}`
    else if (layer.kind === 'card') return layer.node.id
    else if (layer.kind === 'ends') return `ends ${layer.key}: ${layer.headed.length} heads, ${layer.started.length} origins`
    else return layer.kind
  }
  assert.deepEqual(stackedLayers(cards, links, new Set(['lower', 'upper'])).map(name), [
    'still→still',
    'marks',
    'still',
    'ends still: 1 heads, 2 origins',
    'still→lower',
    'lower',
    'ends card lower: 1 heads, 1 origins',
    'lower→upper',
    'upper',
    'ends card upper: 1 heads, 0 origins',
  ])
  // At rest, the order the graph has always drawn.
  assert.deepEqual(stackedLayers(cards, links, new Set()).map(name), [
    'still→lower',
    'lower→upper',
    'still→still',
    'marks',
    'still',
    'lower',
    'upper',
    'ends still: 3 heads, 3 origins',
  ])
})

test('two cards that moved together keep their order after one of them lands', () => {
  // `a` lands at x 40 a frame before the end; `b` is drawn over it from then on.
  const frames = [
    [0, 40],
    [20, 25],
    [40, 35],
    [40, 60],
  ].map(([a, b], index) => ({
    progress: index / 3,
    cards: [card('a', a, 0, index < 2 ? 1 : 0), card('b', b, 0, index < 2 ? 0 : 1)],
  }))
  assert.deepEqual(
    stackingFailures(frames, (frame, index) => ends(frame, index, frames)),
    ['0.6666666666666666: a and b change places on top mid-move'],
  )
})

test('two cards that move one after the other in a move keep their order', () => {
  // `a` moves and lands, then `b` moves, and they swap places on top in between, never overlapping.
  const frames = [
    [0, 100],
    [20, 100],
    [40, 100],
    [40, 120],
    [40, 140],
  ].map(([a, b], index) => ({
    progress: index / 4,
    cards: [card('a', a, 0, index < 2 ? 1 : 0), card('b', b, 0, index < 2 ? 0 : 1)],
  }))
  assert.deepEqual(
    stackingFailures(frames, (frame, index) => ends(frame, index, frames)),
    ['0.5: a and b change places on top mid-move'],
  )
})

test('a move laid out again partway keeps the cards it drew on top over a card that starts moving', async () => {
  const {raisedCards} = await import('../dist/react/graph-canvas/moving-cards.js')
  const node = (id, x) => ({id, x, y: 0, width: 10, height: 10, opacity: 1})
  const frame = nodes => ({nodes, edges: [], junctions: [], blocks: [], width: 300, height: 10})
  // `landed` and `going` were raised in that order; `landed` has arrived, `going` still moves, and `starting` begins.
  const from = frame([node('starting', 200), node('landed', 0), node('going', 50)])
  const to = frame([node('starting', 250), node('landed', 0), node('going', 100)])
  assert.deepEqual(raisedCards(from, to, ['landed', 'going']), ['starting', 'landed', 'going'])
  // Cards it starts carrying keep the order they're drawn in now, whatever order the new layout lists them in.
  const now = frame([node('a', 0), node('b', 20), node('going', 40)])
  const next = frame([node('b', 100), node('a', 120), node('going', 140)])
  assert.deepEqual(raisedCards(now, next, ['going']), ['a', 'b', 'going'])
})

test('a raised card that a move laid out again partway leaves out stays on top while it fades', async () => {
  const {raisedCards} = await import('../dist/react/graph-canvas/moving-cards.js')
  const {morphFrames} = await import('../dist/graph-canvas/view-change.js')
  const node = (id, x) => ({id, x, y: 0, width: 10, height: 10, opacity: 1})
  const frame = nodes => ({nodes, edges: [], junctions: [], blocks: [], width: 300, height: 10})
  // `leaving` was raised crossing `resting`; the new layout leaves it out, so it fades where it is.
  const from = frame([node('resting', 50), node('leaving', 45)])
  const to = frame([node('resting', 50)])
  const raised = raisedCards(from, to, ['leaving'])
  assert.deepEqual(raised, ['leaving'])
  assert.deepEqual(
    morphFrames(from, to, 0.1, new Map(), raised).nodes.map(drawn => drawn.id),
    ['resting', 'leaving'],
  )
})
