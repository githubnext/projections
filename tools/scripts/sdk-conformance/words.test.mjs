// The failures family's verdict on a report's `words` (decision 0119): checked where a case expects them, never part
// of the rest of the comparison, and never a way past the case's secrets.
import assert from 'node:assert/strict'
import {isDeepStrictEqual} from 'node:util'
import test from 'node:test'
import {failuresVerdict} from './tool-cases.mjs'

const words = [{id: 'sdk.extractor-failed', args: {}}]
const report = (failure, exit = 1) => ({value: {exit, report: {protocolVersion: 0, failure}, stderr: 'the whole error'}})
/** A family's own comparison: the answer's value, stderr aside, against the case's expectation. */
const matched = (answer, testCase) =>
  isDeepStrictEqual(answer.value, testCase.expected) ? undefined : `got ${JSON.stringify(answer.value)}`

test('a case that expects words compares them alone, and the rest of the report as it was before them', () => {
  const testCase = {expected: {exit: 1, report: {protocolVersion: 0, failure: {summary: 'The extractor failed'}}, words}}
  assert.equal(failuresVerdict(testCase, report({summary: 'The extractor failed', words}), matched), undefined)
  assert.match(failuresVerdict(testCase, report({summary: 'The extractor failed'}), matched), /words to be/u)
  // A case without words expectations leaves them unchecked.
  const {words: _words, ...unworded} = testCase.expected
  assert.equal(failuresVerdict({expected: unworded}, report({summary: 'The extractor failed', words}), matched), undefined)
})

test("a secret in a message's arguments is a secret in the report", () => {
  const testCase = {
    stdin: {protocolVersion: 0},
    expected: {exit: 1},
    secrets: ['s3cr3t'],
    summaryOfType: 'The extractor failed',
  }
  const leaked = [{id: 'sdk.purpose-failed', args: {purpose: 'reading s3cr3t'}}]
  assert.match(failuresVerdict(testCase, report({summary: 'The extractor failed', words: leaked}), matched), /repeats s3cr3t/u)
  assert.equal(failuresVerdict(testCase, report({summary: 'The extractor failed', words}), matched), undefined)
})
