import assert from 'node:assert/strict'
import test from 'node:test'
import {coverage, unknownSelectors} from './suite.mjs'

const suite = {cases: [{extractor: 'kubernetes-resources'}], uncovered: [{extractor: 'command-output', reason: 'r'}]}

test('a selector that names no case is refused, rather than selecting nothing', () => {
  assert.deepEqual(unknownSelectors(suite, ['kubernetes-resources', 'command-output', 'kubernetes-resource']), [
    '--extractor kubernetes-resource names no case in cases.yaml',
  ])
  assert.deepEqual(unknownSelectors(suite), [])
})

test('every built-in the CLI lists has a case or an uncovered entry, and every entry is a built-in', () => {
  assert.deepEqual(coverage(suite, ['kubernetes-resources', 'openapi-spec']), [
    'cases.yaml: the built-in openapi-spec has no case; add one, or list it as uncovered with a reason',
    "cases.yaml: command-output isn't a built-in this CLI lists",
  ])
})
