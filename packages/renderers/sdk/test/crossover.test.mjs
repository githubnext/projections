import {test} from 'node:test'
import assert from 'node:assert/strict'
import {showsAfter, shownSide} from '../dist/presentation.js'

test('a crossfade shows its before side until the crossover, and its after side from it', () => {
  assert.equal(showsAfter(0), false)
  assert.equal(showsAfter(0.49), false)
  assert.equal(showsAfter(0.5), true)
  assert.equal(showsAfter(0.51), true)
  assert.equal(showsAfter(1), true)
})

test('a row on both sides turns at the crossover; a row on one side shows that side throughout', () => {
  const both = {before: 'b', after: 'a'}
  assert.equal(shownSide(both, 0.49), 'before')
  assert.equal(shownSide(both, 0.5), 'after')
  for (const progress of [0, 0.49, 0.5, 1]) {
    assert.equal(shownSide({after: 'a'}, progress), 'after')
    assert.equal(shownSide({before: 'b'}, progress), 'before')
  }
})
