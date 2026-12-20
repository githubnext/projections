import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import test from 'node:test'
import {fileURLToPath} from 'node:url'
import {filterProblem, selection, suite} from '../sdk-conformance.mjs'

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

test('a filter that matches only declared gaps says so', t => {
  // A declared gap whose ID no case its SDK runs also contains, found from the fixtures before the runner runs.
  const loaded = suite()
  const found = loaded.sdks
    .flatMap(sdk => Object.keys(loaded.gaps.gaps[sdk.language] ?? {}).map(gap => ({sdk, gap})))
    .map(({sdk, gap}) => ({sdk, family: gap.split('/')[0], id: gap.split('/').slice(1).join('/')}))
    .find(({sdk, family, id}) => selection(sdk, loaded, {family, filter: id}).cases.length === 0)
  if (!found) return t.skip('no SDK declares a gap that a filter can select alone')
  const {sdk, family, id} = found
  const {status, stdout} = runner('--sdk', sdk.language, '--family', family, '--filter', id)
  const {problems, results} = JSON.parse(stdout)
  assert.equal(status, 1)
  assert.deepEqual(results, [])
  assert.ok(
    problems[0].includes(`declare as gaps in packages/schemas/fixtures/sdk/gaps.json: ${family}/${id} (${sdk.language})`),
    problems[0],
  )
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
