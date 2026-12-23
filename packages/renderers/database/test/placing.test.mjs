import {test} from 'node:test'
import assert from 'node:assert/strict'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {placingAliases, placingRelationships} from '../node_modules/.cache/test/placing.js'

test('a row presents the relationships that place it in its card, in either revision, and no others', () => {
  const contains = (table, column) => ({id: `contains:${table}->${column}`, kind: 'contains', from: table, to: column})
  const placed = contains('table:jobs', 'column:jobs.class')
  const added = contains('table:jobs', 'column:jobs.reserved_at')
  const key = {id: 'foreign-key:column:jobs.owner->column:users.id', kind: 'foreign-key', from: 'column:jobs.owner', to: 'column:users.id'}
  const ids = ['table:jobs', 'column:jobs.class', 'column:jobs.reserved_at', 'column:jobs.owner', 'column:users.id']
  const model = {
    relationships: [
      {id: placed.id, status: 'unchanged', before: placed, after: placed},
      {id: added.id, status: 'added', after: added},
      {id: key.id, status: 'unchanged', before: key, after: key},
    ],
    entityRow: {before: new Map(ids.map(id => [id, id])), after: new Map(ids.map(id => [id, id]))},
  }
  assert.deepEqual(placingRelationships(model, 'table:jobs', 'column:jobs.class'), [placed.id])
  assert.deepEqual(placingRelationships(model, 'table:jobs', 'column:jobs.reserved_at'), [added.id])
  // A foreign key is drawn as a link of its own, not presented by a row of another card.
  assert.deepEqual(placingRelationships(model, 'table:jobs', 'column:jobs.owner'), [])
  assert.deepEqual(placingAliases(model, 'table:jobs', 'column:jobs.class'), {'data-entity-aliases': JSON.stringify([placed.id])})
  assert.deepEqual(placingAliases(model, 'table:jobs', 'column:jobs.owner'), {})
})
