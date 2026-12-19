import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {filterProblem} from '../sdk-conformance.mjs'

test('an explicit typo fails the runner and suggests the nearest eligible case', () => {
  const script = fileURLToPath(new URL('../sdk-conformance.mjs', import.meta.url))
  const {status, stdout} = spawnSync(
    process.execPath,
    [script, '--sdk', 'typescript', '--family', 'contract', '--filter', 'protocolVersoin', '--base', 'HEAD', '--json'],
    {encoding: 'utf8'},
  )
  assert.equal(status, 1)
  const result = JSON.parse(stdout)
  assert.equal(result.status, 'fail')
  assert.match(result.problems[0], /--filter protocolVersoin.*no cases.*protocolVersion/u)
})

test('a filter only needs a match across the selection and build failures stand on their own', () => {
  const empty = {ran: 0, failures: []}
  const ids = new Set(['example'])
  assert.equal(filterProblem('amp', [empty, {ran: 1, failures: []}], ids), undefined)
  assert.equal(filterProblem(undefined, [empty], ids), undefined)
  assert.equal(filterProblem('amp', [{ran: 0, failures: [{}]}], ids), undefined)
  assert.match(filterProblem('amp', [empty], new Set()), /no cases/u)
})
