import assert from 'node:assert/strict'
import test from 'node:test'

const {measureDepth, depthKey} = await import('../browser/invariants/depth.ts')

/** A card `id` over the box from (left, top) to (right, bottom), at paint order `order`. */
const card = (id, order, [left, top, right, bottom], opacity = 1) => ({id, order, opacity, rect: {left, top, right, bottom}})
/** A link from `from` to `to` with the given drawn parts and ends. */
const link = (from, to, {parts = [], ends = [], tucked = [], opacity = 1} = {}) => ({
  name: `${from} → ${to}`,
  from,
  to,
  opacity,
  tucked,
  parts,
  ends,
})
const mark = (order, line = false, opacity = 1) => ({order, opacity, line})

// `storage` (order 20) is drawn over `api` (order 10) where they overlap, from x 100 to 150.
const api = card('api', 10, [0, 0, 150, 100])
const storage = card('storage', 20, [100, 0, 250, 100])

test('a head drawn with its card under another shows through the card on top', () => {
  const head = {part: 'head', ...mark(30), points: [[120, 50]]}
  const issues = measureDepth({cards: [api, storage], links: [link('app', 'api', {parts: [head]})]})
  assert.deepEqual(issues.map(depthKey), ["app → api's head shows through storage, drawn over its own card api"])
})

test('a head drawn right after its own card is covered by the card drawn over that one', () => {
  const head = {part: 'head', ...mark(11), points: [[120, 50]]}
  assert.deepEqual(measureDepth({cards: [api, storage], links: [link('app', 'api', {parts: [head]})]}), [])
})

test("a line over a card it's tucked under is hidden there, and shows where it isn't", () => {
  const app = card('app', 30, [300, 0, 400, 100])
  const points = [
    [120, 50],
    [200, 50],
  ]
  const tucked = link('api', 'app', {parts: [{part: 'line', ...mark(29, true), points}], tucked: ['storage']})
  assert.deepEqual(measureDepth({cards: [api, storage, app], links: [tucked]}), [])
  const untucked = link('api', 'app', {parts: [{part: 'line', ...mark(29, true), points}]})
  assert.deepEqual(measureDepth({cards: [api, storage, app], links: [untucked]}).map(depthKey), [
    "api → app's line shows through storage, drawn over its own card api",
  ])
})

test('a line drawn with its higher card may pass over a lower card that is none of its own', () => {
  const far = card('far', 40, [300, 0, 400, 100])
  const line = link('storage', 'far', {parts: [{part: 'line', ...mark(39, true), points: [[120, 50]]}]})
  assert.deepEqual(measureDepth({cards: [api, storage, far], links: [line]}), [])
})

test("an end off its card's edge is reported, unless it ends on a block's tray or is hidden", () => {
  const end = (block, order = 30) => ({end: 'to', card: 'storage', point: [300, 50], ...mark(order), block})
  assert.deepEqual(measureDepth({cards: [api, storage], links: [link('app', 'storage', {ends: [end(false)]})]}), [
    {kind: 'end', link: 'app → storage', end: 'to', card: 'storage', distance: 50, at: [300, 50]},
  ])
  assert.deepEqual(measureDepth({cards: [api, storage], links: [link('app', 'storage', {ends: [end(true)]})]}), [])
  const onEdge = {end: 'to', card: 'storage', point: [252, 50], ...mark(30), block: false}
  assert.deepEqual(measureDepth({cards: [api, storage], links: [link('app', 'storage', {ends: [onEdge]})]}), [])
})

test('a faded link, or a card too faint to hide anything, is not judged', () => {
  const head = {part: 'head', ...mark(30), points: [[120, 50]]}
  assert.deepEqual(measureDepth({cards: [api, storage], links: [link('app', 'api', {parts: [head], opacity: 0.1})]}), [])
  const faint = card('storage', 20, [100, 0, 250, 100], 0.3)
  assert.deepEqual(measureDepth({cards: [api, faint], links: [link('app', 'api', {parts: [head]})]}), [])
})
