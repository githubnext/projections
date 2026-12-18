import assert from 'node:assert/strict'
import test from 'node:test'
import {addedGaps} from './ratchet.mjs'

/** A base revision's files: a suite of one family, `protocol`, run by `rust`, which has one gap. */
const base = {
  'packages/schemas/fixtures/sdk/contract.json': JSON.stringify({
    constants: [],
    families: [{name: 'protocol', tier: 'core', cases: 'sdk/protocol.json'}],
  }),
  'packages/schemas/fixtures/sdk/protocol.json': JSON.stringify({cases: [{id: 'ran'}, {id: 'skipped'}]}),
  'packages/schemas/fixtures/sdk/gaps.json': JSON.stringify({gaps: {rust: {'protocol/skipped': 'why'}}}),
  '.sdks/rust.yaml': 'language: rust\ntiers: []\n',
}
const show = path => base[path]

test('a gap for a case an SDK ran in the base revision is added coverage lost', () => {
  const gaps = {gaps: {rust: {'protocol/skipped': 'why', 'protocol/ran': 'now skipped'}}}
  assert.deepEqual(addedGaps(gaps, 'basecommit', show), [
    'gaps.json: rust adds a gap for protocol/ran, which it ran in basecommit: a gap can only be removed, so make the case pass',
  ])
})

test('gaps may come with a new case or a new SDK, and an unchanged or shrinking list passes', () => {
  const gaps = {gaps: {rust: {'protocol/new-case': 'not yet'}, go: {'protocol/ran': 'new SDK'}}}
  assert.deepEqual(addedGaps(gaps, 'basecommit', show), [])
  assert.deepEqual(addedGaps({gaps: {rust: {}}}, 'basecommit', show), [])
})

test('a base revision without the suite has nothing to compare with', () => {
  assert.deepEqual(
    addedGaps({gaps: {rust: {'protocol/ran': 'x'}}}, 'old', () => undefined),
    [],
  )
})
