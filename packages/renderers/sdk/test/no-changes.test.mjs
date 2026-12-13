import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {noChangesWords} from '../dist/presentation.js'

// The CLI words these cases alike (packages/cli/src/render/no_changes.rs).
const {cases} = JSON.parse(readFileSync(new URL('../../../schemas/fixtures/no-changes-wording.json', import.meta.url), 'utf8'))

test('a comparison without changes names the declared noun, else the title, as written', () => {
  assert.ok(cases.length > 0)
  for (const {id, projection, heading, detail, sentence} of cases) {
    assert.deepEqual(noChangesWords(projection), {heading, detail, sentence}, id)
  }
})
