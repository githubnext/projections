// The pull request comment's own words (src/words.mjs): the Action's catalogs in messages/, each message the comment says
// in English, each English message said, and the comment worded in the locale its comparison records.
import test from 'node:test'
import assert from 'node:assert/strict'
import {readdirSync, readFileSync} from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {checkIndex, comparisonComment} from '../src/pull-request/comment.mjs'
import {actionCatalogs, commentWords} from '../src/words.mjs'
import {messageArguments} from '../src/words.generated.mjs'

const sources = fileURLToPath(new URL('../src/', import.meta.url))
const sha = character => character.repeat(40)
const comparison = extra =>
  checkIndex({
    format: 'projections.pull-request-comparison',
    version: 1,
    repository: 'octo/app',
    number: 4,
    base: {revision: sha('a'), ref: 'main', run: 10},
    head: {revision: sha('c'), head: sha('b'), run: 11},
    notes: [],
    projections: [
      {id: 'teams', status: 'changed', notable: true, counts: {added: 2, removed: 0, modified: 1}},
      {id: 'stable', status: 'unchanged', notable: false},
    ],
    ...extra,
  })

/** The message IDs the Action's scripts say: each `'action.…'` literal in src/. */
function saidIds() {
  const files = readdirSync(sources, {recursive: true}).filter(file => file.endsWith('.mjs') && !file.endsWith('.generated.mjs'))
  const text = files.map(file => readFileSync(path.join(sources, file), 'utf8')).join('\n')
  return new Set([...text.matchAll(/'(action\.[a-z][a-z-]*)'/gu)].map(([, id]) => id))
}

test('the comment says every message of the English catalog, and each it says is there', () => {
  assert.deepEqual([...saidIds()].toSorted(), Object.keys(actionCatalogs.en).toSorted())
  for (const [locale, catalog] of Object.entries(actionCatalogs)) {
    for (const id of Object.keys(catalog)) assert.ok(Object.hasOwn(actionCatalogs.en, id), `${locale} has ${id}, which English lacks`)
  }
  assert.throws(() => commentWords(undefined)('action.no-such-message'), /English catalog has no message action\.no-such-message/u)
})

test('each message of each catalog formats without a warning for sample arguments', () => {
  const warnings = []
  const warn = console.warn
  console.warn = message => warnings.push(message)
  try {
    for (const [locale, catalog] of Object.entries(actionCatalogs)) {
      const say = commentWords(locale)
      for (const [id, source] of Object.entries(catalog)) {
        for (const sample of [0, 1, 2]) {
          const args = Object.fromEntries([...messageArguments(source)].map(name => [name, sample]))
          const text = say(id, args)
          assert.ok(text.length > 0, id)
          assert.doesNotMatch(text, /[\u2066-\u2069]/u, `${id} adds no directional isolates`)
        }
      }
    }
  } finally {
    console.warn = warn
  }
  assert.deepEqual(warnings, [])
})

test("the comment is worded in its comparison's locale, each message English lacks in it in English", () => {
  const catalogs = {
    ...actionCatalogs,
    de: {
      'action.affects':
        '.input {$count :integer useGrouping=never}\n.match $count\none {{Dieser Pull Request betrifft {$count} Projektion: {$ids}.}}\n* {{Dieser Pull Request betrifft {$count} Projektionen: {$ids}.}}',
      'action.other-projections':
        '.input {$count :integer useGrouping=never}\n.match $count\none {{{$count} weitere Projektion}}\n* {{{$count} weitere Projektionen}}',
    },
  }
  // de-CH finds de, its shorter tag; a message de lacks is English.
  const german = comparisonComment(comparison({locale: 'de-CH'}), {catalogs})
  assert.match(german, /^Dieser Pull Request betrifft 1 Projektion: \x60teams\x60\.$/mu)
  assert.match(german, /^<details><summary>1 weitere Projektion<\/summary>$/mu)
  assert.match(german, /^2 added, 1 modified\.$/mu)
  assert.match(german, /^\| \x60stable\x60 \| unchanged \|$/mu)
  // Without a locale, and in one with no catalog, the comment is English.
  for (const locale of [undefined, 'ja']) {
    const english = comparisonComment(comparison(locale ? {locale} : {}), {catalogs})
    assert.match(english, /^This pull request affects 1 projection: \x60teams\x60\.$/mu)
    assert.match(english, /^<details><summary>1 other projection<\/summary>$/mu)
  }
  // A locale the compare command's input wouldn't take makes the index invalid.
  for (const locale of ['de_DE', ' de', 'german', 7, '']) {
    assert.throws(() => comparison({locale}), /The comparison index is invalid: the locale is invalid/u, String(locale))
  }
})
