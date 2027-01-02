// The data an exported page holds (`export/data.ts`): what it takes, and what it refuses.
import assert from 'node:assert/strict'
import {test} from 'node:test'
import {parseExport} from '../dist/ui/export/data.js'

const data = extra => ({
  format: 'projections.html-export',
  version: 0,
  document: '',
  engine: {worker: '', wasm: '', comparator: ''},
  renderers: {catalog: [], documents: {}},
  ...extra,
})

test('a page written in a locale (--locale) holds its tag, and refuses one that is no locale', () => {
  assert.equal(parseExport(data({locale: 'pt-BR'})).locale, 'pt-BR')
  assert.equal(parseExport(data({})).locale, undefined)
  for (const locale of ['', 'de_DE', 7]) assert.throws(() => parseExport(data({locale})), String(locale))
})
