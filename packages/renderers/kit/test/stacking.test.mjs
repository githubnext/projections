import assert from 'node:assert/strict'
import test from 'node:test'

const {stackingFailures} = await import('../browser/invariants/stacking.ts')
const {linkDepths, stackedLayers} = await import('../dist/graph-canvas/link-depth.js')

/** A card `size` px square at `x`, `y`, painted `order`th. */
const card = (id, x, y, order, size = 10) => ({id, order, box: {left: x, top: y, right: x + size, bottom: y + size}})
/** The frames at either end are at rest; those between are one move. */
const ends = (frame, index, frames) => index === 0 || index === frames.length - 1

test('cards may overlap while they move, drawn either way; at rest they fail', () => {
  const frames = [0, 0.5, 1].map(progress => ({progress, cards: [card('a', 0, 0, 0), card('b', progress === 0.5 ? 5 : 20, 0, 1)]}))
  assert.deepEqual(
    stackingFailures(frames, (frame, index) => ends(frame, index, frames)),
    [],
  )
  const resting = [0, 1].map(progress => ({progress, cards: [card('a', 0, 0, 0), card('b', 5, 0, 1)]}))
  assert.deepEqual(
    stackingFailures(resting, () => true),
    ['0: cards overlap at rest: a / b', '1: cards overlap at rest: a / b'],
  )
})

/** A card's face, layout units. */
const face = (id, left, top, right, bottom) => ({id, left, top, right, bottom})
/** A straight line from `a` to `b`, as one cubic segment. */
const line = (a, b) => [
  a,
  {x: a.x + (b.x - a.x) / 3, y: a.y + (b.y - a.y) / 3},
  {x: a.x + ((b.x - a.x) * 2) / 3, y: a.y + ((b.y - a.y) * 2) / 3},
  b,
]

// `low` is painted first, `between` over it and `high` over both. `between` slides over `low`'s right edge.
const low = face('low', 0, 0, 100, 40)
const high = face('high', 300, 0, 400, 40)
const covering = face('between', 80, -10, 160, 50)
const apart = face('between', 200, -10, 240, 50)
const passed = face('passed', 200, -10, 240, 50)
const lowToHigh = {fromId: 'low', toId: 'high', shaft: line({x: 100, y: 20}, {x: 300, y: 20})}

test("a line no other card covers is drawn under every card, as at rest, under the boundaries' headings", () => {
  assert.deepEqual(linkDepths([low, high], [lowToHigh]), [{with: undefined, tucked: []}])
  // Covered only where it leaves its lower card, by a card between its two: under every card, it is under that one too.
  assert.deepEqual(linkDepths([low, covering, high], [lowToHigh]), [{with: undefined, tucked: []}])
  // A card over both of its cards covers it: it stays under that card.
  assert.deepEqual(linkDepths([low, high, covering], [lowToHigh]), [{with: undefined, tucked: []}])
})

test('a line a card under its higher one covers is drawn with its higher card, tucked where it leaves the lower', () => {
  // `passed` is drawn under `high` and covers the line's middle: the line passes over it, with `high`.
  assert.deepEqual(linkDepths([low, apart, high], [lowToHigh]), [{with: 'high', tucked: []}])
  assert.deepEqual(linkDepths([low, covering, passed, high], [lowToHigh]), [{with: 'high', tucked: ['between']}])
  // The same line reversed, its lower card at its target: tucked from that end.
  const reversed = {fromId: 'high', toId: 'low', shaft: [...lowToHigh.shaft].toReversed()}
  assert.deepEqual(linkDepths([low, covering, passed, high], [reversed]), [{with: 'high', tucked: ['between']}])
  // A card drawn under both of its cards, covering it, is passed over too.
  const under = face('under', 180, -10, 220, 50)
  assert.deepEqual(linkDepths([under, low, high], [lowToHigh]), [{with: 'high', tucked: []}])
})

test('an end on something that is not a card is lower than every card, and a line between two such is under them all', () => {
  const fromBoundary = {fromId: 'boundary', toId: 'high', shaft: lowToHigh.shaft}
  const betweenBoundaries = {fromId: 'boundary', toId: 'tray', shaft: lowToHigh.shaft}
  // Its end on the boundary, which is lower than every card, lies under `between`: it tucks under it.
  assert.deepEqual(linkDepths([low, covering, passed, high], [fromBoundary, betweenBoundaries]), [
    {with: 'high', tucked: ['between']},
    {with: undefined, tucked: []},
  ])
})

test('each card is painted after the lines drawn with it and before the heads and origins on it', () => {
  const cards = [{id: 'low'}, {id: 'between'}, {id: 'high'}]
  const links = [
    {edge: {fromId: 'low', toId: 'high'}, name: 'low→high'},
    {edge: {fromId: 'high', toId: 'between'}, name: 'high→between'},
    {edge: {fromId: 'boundary', toId: 'tray'}, name: 'boundary→tray'},
  ]
  const depths = [
    {with: 'high', tucked: ['between']},
    {with: 'high', tucked: []},
    {with: undefined, tucked: []},
  ]
  const drawn = stackedLayers(cards, links, depths).map(layer => {
    if (layer.kind === 'link') return `line ${layer.link.name}${layer.tucked.length ? ` under ${layer.tucked.join(' ')}` : ''}`
    if (layer.kind === 'card') return `card ${layer.node.id}`
    if (layer.kind === 'ends') {
      const marks = [...layer.headed.map(link => `head ${link.name}`), ...layer.started.map(link => `origin ${link.name}`)]
      return `ends ${layer.key}: ${marks.join(', ')}`
    }
    return layer.kind
  })
  assert.deepEqual(drawn, [
    'line boundary→tray',
    'marks',
    'ends off cards: head boundary→tray, origin boundary→tray',
    'card low',
    'ends card low: origin low→high',
    'card between',
    'ends card between: head high→between',
    'line low→high under between',
    'line high→between',
    'card high',
    'ends card high: head low→high, origin high→between',
  ])
})
