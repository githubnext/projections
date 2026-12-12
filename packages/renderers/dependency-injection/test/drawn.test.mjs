import {test} from 'node:test'
import assert from 'node:assert/strict'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {diffDrawn, transitionDrawn} from '../node_modules/.cache/test/drawn.js'

const unit = (id, status = 'unchanged', opacity = 1) => ({id, status, opacity})
const link = (fromId, toId, status, opacity = 1) => ({id: `${fromId}->${toId}`, status, opacity, fromId, toId})

test('a dependency that is only rewired is drawn as a change at the cards it joins', () => {
  const units = [unit('a'), unit('b'), unit('c')]
  assert.deepEqual(transitionDrawn(units, [link('a', 'b', 'unchanged')]), {items: 3, changes: 0})
  assert.deepEqual(transitionDrawn(units, [link('a', 'b', 'added')]), {items: 3, changes: 2})
  // What doesn't show isn't drawn: a faded-out card, or a changed link wholly faded out.
  assert.deepEqual(transitionDrawn([...units, unit('d', 'added', 0)], [link('b', 'c', 'removed', 0)]), {items: 3, changes: 0})
  // The diff tones a card that gained dependencies; a link whose injection changed marks both its ends.
  assert.deepEqual(
    diffDrawn(units, [link('b', 'c', 'modified')], card => card.id === 'a'),
    {items: 3, changes: 3},
  )
  assert.deepEqual(
    diffDrawn(units, [], () => false),
    {items: 3, changes: 0},
  )
})
