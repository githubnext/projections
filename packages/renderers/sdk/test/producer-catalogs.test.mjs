import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {formatMessage, messageArguments} from '../dist/presentation.js'

// A producer's English catalog (decision 0222) is formatted by Rust for its fallback and here for viewers: the rules
// comparator's, the extractor SDK's and the CLI's tests format each sample below with the Engine's formatter, and this
// test with `messageformat`.
const read = path => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'))
const catalog = read('../../../comparators/rules/messages/en.json')
const {cases} = read('../../../comparators/rules/tests/fixtures/messages.json')

test("the extractor SDKs' catalog formats each sample as the SDKs' English says it", () => {
  const sdk = read('../../../extractors/sdk/messages/en.json')
  const samples = read('../../../extractors/sdk/tests/fixtures/messages.json').cases
  for (const {id, args, english} of samples) {
    const known = messageArguments(sdk[id])
    assert.ok(
      Object.keys(args).every(name => known.has(name)),
      `${id} takes ${[...known]}`,
    )
    assert.equal(formatMessage(sdk[id], 'en', args, {isolate: false}), english, `${id} ${JSON.stringify(args)}`)
  }
  assert.deepEqual(new Set(samples.map(({id}) => id)), new Set(Object.keys(sdk)), 'every message has a sample')
})

test("the CLI's catalog formats each sample as the English the CLI writes", () => {
  const cli = read('../../../cli/messages/en.json')
  const samples = read('../../../cli/tests/fixtures/messages.json').cases
  for (const {id, args, english} of samples) {
    const known = messageArguments(cli[id])
    assert.ok(
      Object.keys(args).every(name => known.has(name)),
      `${id} takes ${[...known]}`,
    )
    // Code as prose's code spans, as the CLI's English says a projection's ID or a commit.
    assert.equal(formatMessage(cli[id], 'en', args, {isolate: false, code: 'prose'}), english, `${id} ${JSON.stringify(args)}`)
  }
  assert.deepEqual(new Set(samples.map(({id}) => id)), new Set(Object.keys(cli)), 'every message has a sample')
})

test("the rules comparator's catalog formats each sample as the comparator's English says it", () => {
  for (const {id, args, english} of cases) {
    const source = catalog[id]
    const known = messageArguments(source)
    assert.ok(
      Object.keys(args).every(name => known.has(name)),
      `${id} takes ${[...known]}`,
    )
    // Code as prose's code spans, as the comparator's English says it.
    assert.equal(formatMessage(source, 'en', args, {isolate: false, code: 'prose'}), english, `${id} ${JSON.stringify(args)}`)
  }
})
