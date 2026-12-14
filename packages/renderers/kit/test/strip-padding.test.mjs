import {test} from 'node:test'
import assert from 'node:assert/strict'
import {stripPadding} from '../dist/react/graph-canvas/framing.js'

// `graphPadding` (constants.ts): the space between the frame and a fitted graph, CSS px.
const padding = 16

/** The gaps a fitted drawing keeps: above it, and from it to the visible foot (the strip's top, or its bottom while blank). */
function gaps({top, y}, strip) {
  const foot = strip.blank > 0 ? strip.reach - strip.blank : strip.reach
  return {above: top, below: y - foot}
}

test('without a strip the padding is the space asked for', () => {
  assert.deepEqual(stripPadding(padding, padding, {reach: 0, blank: 0}), {top: padding, y: padding})
})

test("a strip that shows keeps the drawing graphPadding clear of its top edge, as far as the frame's top", () => {
  const strip = {reach: 35, blank: 0}
  const result = stripPadding(padding, padding, strip)
  assert.deepEqual(result, {top: padding, y: 35 + padding})
  assert.deepEqual(gaps(result, strip), {above: padding, below: padding})
})

for (const blank of [30, 35, 45]) {
  test(`a ${blank} px strip blank until something is focused centres the drawing over the visible stage`, () => {
    const strip = {reach: blank, blank}
    const result = stripPadding(padding, padding, strip)
    const {above, below} = gaps(result, strip)
    assert.equal(above, below)
    // Focusing shows the strip without refitting: the drawing stays clear of it.
    assert.ok(result.y >= strip.reach)
    // Whole pixels between the drawing and the frame's edges.
    assert.ok(Number.isInteger(result.top) && Number.isInteger(result.y))
    // The room the strip takes is moved, not added, where half of it fits in the padding below.
    if (blank / 2 <= padding) assert.ok(result.top + result.y - (padding + strip.reach + padding) <= 1)
  })
}

test("a blank strip floating over the host's band balances only its own height", () => {
  // The strip floats 56 px up, over the host's summary bar: its bottom edge is the stage's visible foot.
  const strip = {reach: 56 + 30, blank: 30}
  const result = stripPadding(padding, padding, strip)
  assert.deepEqual(gaps(result, strip), {above: padding + 15, below: padding + 15})
  assert.deepEqual(result, {top: padding + 15, y: 56 + 30 + padding - 15})
})
