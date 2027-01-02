import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {messageArguments} from '../dist/presentation.js'

// The CLI refuses a definition catalog's reworded message by the same verdicts (packages/cli/src/artifact/catalog/syntax.rs).
const {cases} = JSON.parse(readFileSync(new URL('../../../schemas/fixtures/message-syntax.json', import.meta.url), 'utf8'))

/** The name of the error `source` fails to read with, `null` when it reads. */
function verdict(source) {
  try {
    messageArguments(source)
    return null
  } catch (error) {
    return error.type
  }
}

test('a message is MessageFormat 2, or fails with the error the CLI reports for it', () => {
  assert.ok(cases.length > 0)
  for (const {id, source, error} of cases) assert.equal(verdict(source), error, id)
})
