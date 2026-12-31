import assert from 'node:assert/strict'
import {test} from 'node:test'
import {model} from '../src/model.ts'
import {postgresIdentifier} from '../src/names.ts'
import {supportedNode} from '../src/node.ts'
import {columnType, unqualified} from '../src/sql.ts'

test('type arguments normalize across versions without changing enum values', () => {
  assert.deepEqual(columnType('numeric(8, 2)[][]', 0), columnType('numeric(8,2)', 2))
  assert.equal(columnType("enum('a, b', 'c')", 0).type, "enum('a, b','c')")
})

test('checks keep qualifiers in strings, comments and schema-qualified references', () => {
  const suffix = ` <> 'it''s "books".title' /* "books".price */ AND "archive". "books"."id" = $tag$"books".x$tag$`
  assert.equal(unqualified('postgresql', 'books', `"books"."title"${suffix}`), `"title"${suffix}`)
  assert.equal(unqualified('mysql', 'books', "`books`.`title` <> 'it\\'s `books`.title'"), "`title` <> 'it\\'s `books`.title'")
})

test('SQLite checks and partial indexes preserve string literals after a backslash', () => {
  const sql = String.raw`"books"."sep" = '\' AND "books"."label" <> 'see "books"."x"'`
  const expected = String.raw`"sep" = '\' AND "label" <> 'see "books"."x"'`
  const at = {path: 'snapshot.json'}
  const {tables} = model('sqlite', [
    {entityType: 'tables', name: 'books', at},
    {entityType: 'checks', table: 'books', name: 'valid_label', value: sql, at},
    {entityType: 'indexes', table: 'books', name: 'label_idx', columns: [{value: 'label'}], where: sql, at},
  ])
  const constraints = tables[0]?.constraints
  assert.ok(constraints)
  assert.equal(constraints.find(item => item.data.type === 'check')?.data.expression, expected)
  assert.equal(constraints.find(item => item.data.type === 'index')?.data.where, expected)
})

test('PostgreSQL reads a backslash as an escape only in an E string', () => {
  const plain = String.raw`"books"."sep" <> '\' AND "books"."label" <> 'see "books"."x"'`
  assert.equal(unqualified('postgresql', 'books', plain), String.raw`"sep" <> '\' AND "label" <> 'see "books"."x"'`)
  const escaped = String.raw`"books"."sep" <> E'\'' AND "books"."label" <> e'see "books"."x"'`
  assert.equal(unqualified('postgresql', 'books', escaped), String.raw`"sep" <> E'\'' AND "label" <> e'see "books"."x"'`)
  for (const gap of ['\n', ' -- note\n  ', '\n-- note\n']) {
    const continued = String.raw`"books"."sep" <> E'prefix'` + gap + String.raw`'\'' AND "books"."label" <> 'see "books"."x"'`
    const expected = String.raw`"sep" <> E'prefix'` + gap + String.raw`'\'' AND "label" <> 'see "books"."x"'`
    assert.equal(unqualified('postgresql', 'books', continued), expected)
  }
})

test('PostgreSQL identifiers keep 63 bytes without splitting a character', () => {
  assert.equal(postgresIdentifier('a'.repeat(70)), 'a'.repeat(63))
  assert.equal(postgresIdentifier('é'.repeat(40)), 'é'.repeat(31))
  assert.equal(postgresIdentifier('books'), 'books')
})

test('the reader runs on the Node.js releases Drizzle Kit names: 20.19, 22.12 and newer', () => {
  for (const version of ['20.19.0', '20.20.1', '22.12.0', '23.0.0', '24.1.0', '26.15.1']) assert.ok(supportedNode(version), version)
  for (const version of ['18.20.0', '20.18.3', '21.7.3', '22.11.0']) assert.ok(!supportedNode(version), version)
})
