import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {test} from 'node:test'
import type {Definition} from '@githubnext/projections-schemas'
import {Request, estimateTokens} from '../src/extractor.ts'
import {tokenPieces} from '../src/extractor/tokens.ts'

// The reference estimator's answers (packages/tokens), which this port must give exactly.
interface Case {
  id: string
  text: string
  estimator: string
  family?: string
  expected?: unknown
  pieces?: unknown
  error?: string
}
const fixture = new URL('../../schemas/fixtures/token-estimates.json', import.meta.url)
const isFixture = (value: unknown): value is {cases: Case[]} =>
  typeof value === 'object' && value !== null && 'cases' in value && Array.isArray(value.cases)
const parsed: unknown = JSON.parse(readFileSync(fixture, 'utf8'))
assert.ok(isFixture(parsed), 'the fixture lists cases')
const {cases} = parsed

for (const c of cases) {
  test(`token estimates: ${c.id}`, () => {
    const settings = {estimator: c.estimator, ...(c.family ? {family: c.family} : {})}
    if (c.error !== undefined) {
      assert.throws(() => estimateTokens(c.text, settings), {message: c.error})
      return
    }
    assert.deepEqual(estimateTokens(c.text, settings), c.expected)
    if (c.pieces !== undefined) assert.deepEqual(tokenPieces(c.text, c.estimator), c.pieces)
  })
}

test("a request estimates with the definition's estimator, and without one says how to name it", () => {
  const request = (definition: Definition) =>
    new Request({
      protocolVersion: 0,
      projection: {id: 'p', definition},
      repository: {
        mode: 'in-place',
        root: '/repo',
        project: '',
        revision: {kind: 'working-tree', ref: 'HEAD', commit: '0123456789abcdef0123456789abcdef01234567', dirty: false},
      },
      capabilities: {trusted: false, network: false},
    })
  const pinned = request({id: 'p', extractor: 'x', renderer: 'graph', tokens: {estimator: '1', family: 'claude'}})
  assert.deepEqual(pinned.estimateTokens('Hello there'), estimateTokens('Hello there', {estimator: '1', family: 'claude'}))
  assert.equal(pinned.estimateTokens('Hello there', {family: 'o200k'}).family, 'o200k')
  assert.throws(() => request({id: 'p', extractor: 'x', renderer: 'graph'}).estimateTokens('x'), /"tokens": \{"estimator": "1"\}/u)
})

test('a word too long to spread into arguments still estimates', () => {
  const estimate = estimateTokens('ภาษาไทย'.repeat(40_000), {estimator: '1'})
  assert.ok(estimate.estimate > 0)
})
