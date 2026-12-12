// Unit tests of how long ago an observation was, loaded from source with Node's type stripping. The sides of a pair
// are named by the CLI (`packages/cli/src/history/describe/sides.rs`), and tested there.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {relativeAge} from '../src/labels.ts'

const now = Date.parse('2026-11-08T12:00:00Z')

test('relative ages', () => {
  assert.equal(relativeAge('2026-11-08T11:59:30Z', now), 'just now')
  assert.equal(relativeAge('2026-11-08T11:55:00Z', now), '5 minutes ago')
  assert.equal(relativeAge('2026-11-08T11:00:00Z', now), '1 hour ago')
  assert.equal(relativeAge('2026-11-07T12:00:00Z', now), 'yesterday')
  assert.equal(relativeAge('2026-11-06T12:00:00Z', now), '2 days ago')
  assert.equal(relativeAge('2026-10-18T12:00:00Z', now), '3 weeks ago')
  assert.equal(relativeAge('2024-11-08T12:00:00Z', now), '2 years ago')
  assert.equal(relativeAge(undefined, now), undefined)
  assert.equal(relativeAge('not a date', now), undefined)
})
