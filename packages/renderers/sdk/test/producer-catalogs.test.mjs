import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {formatMessage, messageArguments} from '../dist/presentation.js'

// A producer's English catalog (decision 0119) is formatted by Rust for its fallback and here for viewers: the rules
// comparator's tests format each sample below with the Engine's formatter, and this test with `messageformat`.
const read = path => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'))
const catalog = read('../../../comparators/rules/messages/en.json')
const {cases} = read('../../../comparators/rules/tests/fixtures/messages.json')

test("the rules comparator's catalog formats each sample as the comparator's English says it", () => {
  for (const {id, args, english} of cases) {
    const source = catalog[id]
    const known = messageArguments(source)
    assert.ok(
      Object.keys(args).every(name => known.has(name)),
      `${id} takes ${[...known]}`,
    )
    // Code as Markdown code spans, as the comparator's English says it.
    assert.equal(formatMessage(source, 'en', args, {isolate: false, code: 'markdown'}), english, `${id} ${JSON.stringify(args)}`)
  }
})
