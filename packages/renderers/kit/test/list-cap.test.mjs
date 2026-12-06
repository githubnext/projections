import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comparisonModel, listCap} from '../dist/index.js'
import {compare} from './engine.mjs'

const extraction = (entities, relationships = []) => ({protocolVersion: 0, schema: 'api/v0', entities, relationships})
const entity = (id, kind, signature) => ({id, kind, label: id, data: {signature}})
const contains = (from, to) => ({id: `${from}>${to}`, kind: 'contains', from, to})

test('a capped list draws every change, each with what contains it, then the rest in list order', async () => {
  const operations = response => Array.from({length: 8}, (_, index) => entity(`op${index}`, 'operation', `→ ${response}`))
  const schema = entity('schema', 'schema', 'object')
  const before = extraction(
    [
      ...operations('Error'),
      schema,
      entity('schema id', 'property', 'id: string'),
      entity('z', 'schema', 'z'),
      entity('zz', 'schema', 'zz'),
    ],
    [contains('schema', 'schema id')],
  )
  const after = extraction(
    [
      ...operations('NotFound'),
      schema,
      entity('schema id', 'property', 'id: integer'),
      entity('schema new', 'property', 'n'),
      entity('z', 'schema', 'z'),
      entity('zz', 'schema', 'zz'),
    ],
    [contains('schema', 'schema id'), contains('schema', 'schema new')],
  )
  const model = comparisonModel(before, after, await compare(before, after))
  const rows = model.entities
  // Up to the limit, every row.
  assert.equal(listCap(model, rows, rows.length).include.size, rows.length)
  // Ten changes past a limit of five: every one is drawn, with the schema containing two of them, and nothing else.
  const cap = listCap(model, rows, 5)
  assert.deepEqual([...cap.include].toSorted(), [
    'op0',
    'op1',
    'op2',
    'op3',
    'op4',
    'op5',
    'op6',
    'op7',
    'schema',
    'schema id',
    'schema new',
  ])
  assert.equal(cap.leftOut, 2)
  // With room past the changes, the rest follow in list order.
  const roomy = listCap(model, rows, 12)
  assert.deepEqual(
    rows.filter(row => roomy.include.has(row.id)).map(row => row.id),
    rows.map(row => row.id).filter(id => id !== 'zz'),
  )
  // The changes a scope names, whatever the rows' statuses.
  assert.deepEqual([...listCap(model, rows, 1, new Set(['z', 'op7'])).include].toSorted(), ['op7', 'z'])
})

test('a capped list of thousands of changes draws them all, quickly', async () => {
  const many = Array.from({length: 9_000}, (_, index) => entity(`op${String(index).padStart(5, '0')}`, 'operation', 'x'))
  const before = extraction([]),
    after = extraction(many)
  const model = comparisonModel(before, after, await compare(before, after))
  const start = performance.now()
  assert.equal(listCap(model, model.entities, 500).include.size, 9_000)
  assert.ok(performance.now() - start < 1000)
})
