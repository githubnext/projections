import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {filterProblem} from '../sdk-conformance.mjs'

const script = fileURLToPath(new URL('../sdk-conformance.mjs', import.meta.url))
const runner = (...argv) => spawnSync(process.execPath, [script, ...argv, '--base', 'HEAD', '--json'], {encoding: 'utf8'})

test('an explicit typo fails the runner and suggests the nearest eligible case', () => {
  const {status, stdout} = runner('--sdk', 'typescript', '--family', 'contract', '--filter', 'protocolVersoin')
  assert.equal(status, 1)
  const result = JSON.parse(stdout)
  assert.equal(result.status, 'fail')
  assert.match(result.problems[0], /--filter protocolVersoin.*no cases.*protocolVersion/u)
})

test('a filter that selects nothing fails before any driver builds', () => {
  // .NET's driver takes a `dotnet build`: a miss reports no results, as no SDK ran.
  const {status, stdout} = runner('--sdk', 'dotnet', '--filter', 'nonexistent-123')
  assert.equal(status, 1)
  assert.deepEqual(JSON.parse(stdout).results, [])
})

test('a filter that matches only declared gaps says so', () => {
  const {status, stdout} = runner('--sdk', 'go', '--family', 'protocol', '--filter', 'items-that-are-a-string')
  assert.equal(status, 1)
  assert.match(JSON.parse(stdout).problems[0], /declare as gaps.*protocol\/items-that-are-a-string \(go\)/u)
})

test('a filter only needs a match across the selection', () => {
  const sdk = {language: 'example'}
  const none = {sdk, selected: {cases: [], eligible: ['example'], gapped: []}}
  const some = {sdk, selected: {cases: [{}], eligible: ['example'], gapped: []}}
  assert.equal(filterProblem('amp', [none, some]), undefined)
  assert.equal(filterProblem(undefined, [none]), undefined)
  assert.match(filterProblem('amp', [none]), /no cases.*closest case IDs: example/u)
  const gapped = {sdk, selected: {cases: [], eligible: [], gapped: ['protocol/amp']}}
  assert.match(filterProblem('amp', [none, gapped]), /gaps.*protocol\/amp \(example\)/u)
})
