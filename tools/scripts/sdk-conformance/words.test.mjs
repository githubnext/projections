// The failures family's verdict on a report's `words` (decision 0119): checked where a case expects them, never part
// of the rest of the comparison, and never a way past the case's secrets.
import assert from 'node:assert/strict'
import {isDeepStrictEqual} from 'node:util'
import test from 'node:test'
import {readFileSync} from 'node:fs'
import {failuresVerdict} from './tool-cases.mjs'
import {READER_BOUNDS} from './words.mjs'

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

test("a report's words say its summary in the catalog's English, else the case fails", () => {
  const testCase = {expected: {exit: 1, report: {protocolVersion: 0, failure: {summary: 'Building failed: sh exited with exit code 3'}}}}
  const said = [
    {id: 'sdk.purpose-failed', args: {purpose: 'Building'}},
    {id: 'sdk.tool-exited', args: {tool: 'sh', code: 3}},
  ]
  const summary = 'Building failed: sh exited with exit code 3'
  assert.equal(failuresVerdict(testCase, report({summary, words: said}), matched), undefined)
  const otherwise = [said[0], {id: 'sdk.tool-exited', args: {tool: 'sh', code: 4}}]
  assert.match(failuresVerdict(testCase, report({summary, words: otherwise}), matched), /words to say/u)
  // Arguments as a list rather than an object, which a report's reader drops.
  const listed = [{id: 'sdk.extractor-failed', args: []}]
  const failed = {expected: {exit: 1, report: {protocolVersion: 0, failure: {summary: 'The extractor failed'}}}}
  assert.match(failuresVerdict(failed, report({summary: 'The extractor failed', words: listed}), matched), /list of messages/u)
  // An argument the reader can't take, though the message never says it.
  for (const extra of [{nested: 'x'}, 1.5, [1], true, null]) {
    const unread = [{id: 'sdk.extractor-failed', args: {extra}}]
    assert.match(failuresVerdict(failed, report({summary: 'The extractor failed', words: unread}), matched), /list of messages/u)
  }
  const unknown = [{id: 'sdk.never-said', args: {}}]
  assert.match(failuresVerdict(testCase, report({summary, words: unknown}), matched), /catalog hasn't: sdk\.never-said/u)
})

test('a worded case needs words beside its summary, and an unworded one none', () => {
  const summary = 'The extractor failed'
  const expected = {exit: 1, report: {protocolVersion: 0, failure: {summary}}}
  assert.match(failuresVerdict({expected, worded: true}, report({summary}), matched), /got none/u)
  assert.equal(failuresVerdict({expected, worded: true}, report({summary, words}), matched), undefined)
  assert.match(failuresVerdict({expected, worded: false}, report({summary, words}), matched), /expected no words/u)
  assert.equal(failuresVerdict({expected, worded: false}, report({summary}), matched), undefined)
})

test("words past the report reader's bounds fail, as the reader would drop them all", () => {
  // The reader's own bounds, read from its source, so the runner can't drift from them.
  const source = readFileSync(new URL('../../../packages/extractors/sdk/src/report/structured.rs', import.meta.url), 'utf8')
  const bound = name => Number(source.match(new RegExp(`const ${name}: usize = (\\d+);`, 'u'))?.[1])
  assert.deepEqual(READER_BOUNDS, {
    words: bound('MAX_WORDS'),
    idChars: bound('MAX_ID_CHARS'),
    args: bound('MAX_ARGS'),
    argNameChars: bound('MAX_ARG_NAME_CHARS'),
    listItems: bound('MAX_LIST_ITEMS'),
  })
  const summary = 'The extractor failed'
  const testCase = {expected: {exit: 1, report: {protocolVersion: 0, failure: {summary}}}, worded: true}
  const verdict = said => failuresVerdict(testCase, report({summary, words: said}), matched)
  const failed = args => [{id: 'sdk.extractor-failed', args}]
  const many = count => Object.fromEntries(Array.from({length: count}, (_, index) => [`a${index}`, '']))
  assert.equal(verdict(failed(many(READER_BOUNDS.args))), undefined)
  for (const past of [
    failed(many(READER_BOUNDS.args + 1)),
    failed({['n'.repeat(READER_BOUNDS.argNameChars + 1)]: ''}),
    failed({'': ''}),
    failed({list: Array.from({length: READER_BOUNDS.listItems + 1}, () => 'x')}),
    [{id: `sdk.${'x'.repeat(READER_BOUNDS.idChars)}`, args: {}}],
    [{id: 'SDK.extractor-failed', args: {}}],
    Array.from({length: READER_BOUNDS.words + 1}, () => failed({})[0]),
  ]) {
    assert.match(verdict(past), /list of messages/u, JSON.stringify(past).slice(0, 120))
  }
})
