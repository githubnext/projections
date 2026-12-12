import {test} from 'node:test'
import assert from 'node:assert/strict'
import {emphasisThresholds, isAnnounced, isDrawn, isShown} from '../dist/index.js'

test("a change's mark is drawn above its threshold and said from its own, higher one", () => {
  const {drawn, announced} = emphasisThresholds
  assert.ok(drawn < announced)
  // Drawn strictly above: a mark faded to the threshold itself is left out.
  assert.equal(isDrawn(drawn), false)
  assert.equal(isDrawn(drawn + 0.001), true)
  // Said from the threshold itself, as every renderer does (the database's rows included, since #797).
  assert.equal(isAnnounced(announced), true)
  assert.equal(isAnnounced(announced - 0.001), false)
  // Between them a mark is faintly drawn but not yet said.
  const faint = (drawn + announced) / 2
  assert.equal(isDrawn(faint) && !isAnnounced(faint), true)
})

test('something fading is drawn at all only above the least opacity', () => {
  assert.equal(isShown(emphasisThresholds.present), false)
  assert.equal(isShown(emphasisThresholds.present * 2), true)
  assert.equal(isShown(0), false)
})
