import assert from 'node:assert/strict'
import {test} from 'node:test'
import {deprecatedPointers, ledgerProblems} from './removed-in-v1.mjs'

const schema = {
  $defs: {
    volatile: {properties: {path: {type: 'string'}, generated: {type: 'boolean', deprecated: true}}},
    'a/b': {anyOf: [{type: 'string'}, {type: 'object', deprecated: true}]},
  },
}
const entry = (pointer, fields = {}) => ({
  schema: 'extraction/v0',
  pointer,
  replacement: 'The top-level list.',
  upgrade: 'Moves there.',
  decision: '0083',
  ...fields,
})

test('deprecated nodes are found as escaped pointers, in document order', () => {
  assert.deepEqual(deprecatedPointers(schema), ['/$defs/volatile/properties/generated', '/$defs/a~1b/anyOf/1'])
})

test('a deprecated node without a ledger entry fails, and one with an entry passes', () => {
  const both = {removals: [entry('/$defs/volatile/properties/generated'), entry('/$defs/a~1b/anyOf/1')]}
  assert.deepEqual(ledgerProblems({'extraction/v0': schema}, both), [])
  const problems = ledgerProblems({'extraction/v0': schema}, {removals: [entry('/$defs/volatile/properties/generated')]})
  assert.deepEqual(
    problems.map(problem => problem.pointer),
    ['/$defs/a~1b/anyOf/1'],
  )
  assert.match(problems[0].message, /no entry/u)
  // A later major's deprecations aren't removed in v1, so this ledger doesn't list them.
  assert.deepEqual(ledgerProblems({'extraction/v0': schema, 'comparison/v1': schema}, both), [])
})

test('an entry may precede its mark, but must name a node of a v0 schema and say what replaces it', () => {
  const schemas = {'extraction/v0': schema, 'comparison/v1': {}}
  const listed = [entry('/$defs/volatile/properties/generated'), entry('/$defs/a~1b/anyOf/1')]
  assert.deepEqual(ledgerProblems(schemas, {removals: [...listed, entry('/$defs/volatile/properties/path')]}), [])
  const messages = removals => ledgerProblems(schemas, {removals: [...listed, ...removals]}).map(problem => problem.message)
  assert.match(messages([entry('/$defs/volatile/properties/basis')])[0], /no node at/u)
  assert.match(messages([entry('/$defs/volatile/properties/path', {schema: 'comparison/v0'})])[0], /no schema/u)
  assert.match(messages([entry('/$defs', {schema: 'comparison/v1'})])[0], /only a v0 schema/u)
  assert.match(messages([entry('/$defs/volatile/properties/path', {upgrade: ' '})])[0], /lacks upgrade/u)
  assert.match(messages([entry('/$defs/volatile/properties/generated')])[0], /listed twice/u)
})

test('literal values are not deprecations, and a deprecated root is listed with the empty pointer', () => {
  const literal = {default: {deprecated: true}, examples: [{deprecated: true}], properties: {a: {const: {deprecated: true}}}}
  assert.deepEqual(deprecatedPointers(literal), [])
  // A field or definition named like a literal keyword is still a schema.
  const named = {properties: {default: {deprecated: true}}, $defs: {enum: {deprecated: true}}}
  assert.deepEqual(deprecatedPointers(named), ['/properties/default', '/$defs/enum'])
  const root = {deprecated: true}
  assert.deepEqual(ledgerProblems({'extraction/v0': root}, {removals: [entry('')]}), [])
})

test("a removal is done only once the schema's v1 ships without the node", () => {
  const listed = {removals: [entry('/$defs/volatile/properties/generated'), entry('/$defs/a~1b/anyOf/1')]}
  // v1 dropped both nodes: their entries are stale, and v0's marks need none.
  assert.deepEqual(ledgerProblems({'extraction/v0': schema, 'extraction/v1': {}}, {removals: []}), [])
  const stale = ledgerProblems({'extraction/v0': schema, 'extraction/v1': {}}, listed)
  assert.deepEqual(
    stale.map(problem => problem.message),
    ['extraction/v1 has shipped without it: remove the entry', 'extraction/v1 has shipped without it: remove the entry'],
  )
  // v1 still has the nodes: the entries stay required.
  assert.deepEqual(ledgerProblems({'extraction/v0': schema, 'extraction/v1': schema}, listed), [])
  const unresolved = ledgerProblems({'extraction/v0': schema, 'extraction/v1': schema}, {removals: []})
  assert.equal(unresolved.length, 2)
  assert.match(unresolved[0].message, /no entry/u)
})
