import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comparisonModel, listCap} from '../dist/index.js'
import {compare} from './engine.mjs'

const extraction = (entities, relationships = []) => ({protocolVersion: 0, schema: 'api/v0', entities, relationships})
const entity = (id, kind, signature) => ({id, kind, label: id, data: {signature}})
const contains = (from, to) => ({id: `${from}>${to}`, kind: 'contains', from, to})

test('a capped list draws every kind of change first, each with what contains it, then the rest in list order', async () => {
  const operations = response => Array.from({length: 8}, (_, index) => entity(`op${index}`, 'operation', `→ ${response}`))
  const schema = entity('schema', 'schema', 'object')
  const before = extraction(
    [...operations('Error'), schema, entity('schema id', 'property', 'id: string'), entity('z', 'schema', 'z')],
    [contains('schema', 'schema id')],
  )
  const after = extraction(
    [
      ...operations('NotFound'),
      schema,
      entity('schema id', 'property', 'id: integer'),
      entity('schema new', 'property', 'n'),
      entity('z', 'schema', 'z'),
    ],
    [contains('schema', 'schema id'), contains('schema', 'schema new')],
  )
  const model = comparisonModel(before, after, await compare(before, after))
  const rows = model.entities
  // Up to the limit, every row.
  assert.equal(listCap(model, rows, rows.length).include.size, rows.length)
  // Eight modified operations, a modified and an added property: the properties take their turns, with their schema.
  const cap = listCap(model, rows, 5)
  assert.deepEqual([...cap.include].toSorted(), ['op0', 'op1', 'schema', 'schema id', 'schema new'])
  assert.equal(cap.leftOut, rows.length - 5)
  assert.equal(cap.changesLeftOut, 6)
  // With room for every change, the rest follow in list order.
  const roomy = listCap(model, rows, 11)
  assert.deepEqual(
    rows.filter(row => roomy.include.has(row.id)).map(row => row.id),
    rows.map(row => row.id).filter(id => id !== 'z'),
  )
  // The changes a scope names, whatever the rows' statuses.
  assert.deepEqual([...listCap(model, rows, 2, new Set(['z', 'op7'])).include].toSorted(), ['op7', 'z'])
})
