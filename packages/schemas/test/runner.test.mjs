import assert from 'node:assert/strict'
import {test} from 'node:test'
import {decodeRunnerResponse, isRunnerResponse, RunnerResponseError} from '../dist/runner/index.js'

const rejects = (name, value, request, pointer) =>
  assert.throws(
    () => decodeRunnerResponse(name, value),
    error =>
      error instanceof RunnerResponseError && error.request === request && error.pointer === pointer && error.message.includes(pointer),
  )

const change = {before: 'a', after: 'b', title: 'Change', number: null, kind: 'commit', date: '2026-01-01T00:00:00Z'}
const candidate = {
  id: 'repository-map',
  title: 'Repository map',
  description: 'Files',
  extractor: 'repository-map',
  schema: 'treemap/v0',
  renderer: 'treemap',
  requiresTrust: false,
  basis: {pattern: '**/*', count: 2, examples: ['a.ts']},
  adopted: null,
  definition: {id: 'repository-map', extractor: 'repository-map', renderer: 'treemap'},
}
const sweep = {id: 's', status: 'completed', error: null, changes: [change], projections: [{projection: 'map', status: 'ready'}], cells: []}
const cell = {
  projection: 'map',
  before: 'a',
  after: 'b',
  status: 'changed',
  changes: 1,
  steps: 1,
  counts: {entities: {added: 1}, relationships: {}},
}

test('a well-formed response decodes as itself, with opaque documents passed through', () => {
  const explore = {session: true, candidates: [candidate]}
  assert.equal(decodeRunnerResponse('explore', explore), explore)
  assert.equal(decodeRunnerResponse('sweep', {sweep: {...sweep, cells: [cell]}}).sweep.cells[0], cell)
  const document = {format: 'projections.extraction', version: 0, extraction: {anything: true}}
  assert.equal(decodeRunnerResponse('document', {document}).document, document)
})

test('a malformed nested entry is a boundary error naming the request and its JSON pointer', () => {
  rejects('adopt', {files: [null], digest: 'sha256:00', written: false}, 'POST /api/adopt', '/files/0')
  const {basis: _, ...unexplained} = candidate
  rejects('explore', {session: false, candidates: [candidate, unexplained]}, 'GET /api/explore', '/candidates/1')
  rejects('sweep', {sweep: {...sweep, cells: [{...cell, changes: 'one'}]}}, 'GET /api/sweep', '/sweep/cells/0/changes')
  rejects('document', {document: {format: 'projections.snapshot', version: 0}}, 'GET /api/document', '/document/format')
  assert.throws(() => decodeRunnerResponse('sweep', {sweep: {...sweep, cells: [{...cell, status: 'skipped'}]}}), {
    message: `The local runner's response to GET /api/sweep is invalid at /sweep/cells/0/status: must be one of "changed", "unchanged", "failed"`,
  })
  assert.equal(isRunnerResponse('changes', {generation: 3, changes: ['definitions'], complete: true}), true)
  assert.equal(isRunnerResponse('changes', {generation: -1, changes: [], complete: true}), false)
  assert.throws(() => decodeRunnerResponse('pairs', null), {message: /GET \/api\/pairs is invalid at its root: must be object/u})
})

test('the definitions decode with their invalid files, whose diagnostics are those the CLI lists', () => {
  const diagnostic = {
    code: 'INVALID_DEFINITION',
    severity: 'error',
    message: 'extractor must be a string',
    path: '.projections/broken/projection.json',
    location: {path: '.projections/broken/projection.json', line: 1, column: 20},
    pointer: '/extractor',
  }
  const definitions = {
    definitions: [{id: 'map', extractor: 'repository-map', renderer: 'treemap'}],
    policies: [{id: 'map', requiresTrust: false, rendererRequiresTrust: false}],
    rules: [],
    invalid: [{id: 'broken', path: '.projections/broken/projection.json', diagnostics: [diagnostic]}],
    ref: 'working-tree',
    executionAuthorized: false,
  }
  assert.equal(decodeRunnerResponse('definitions', definitions), definitions)
  const {location: _, ...unlocated} = diagnostic
  rejects(
    'definitions',
    {...definitions, invalid: [{...definitions.invalid[0], diagnostics: [unlocated]}]},
    'GET /api/definitions',
    '/invalid/0/diagnostics/0',
  )
})
