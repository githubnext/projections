import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createRequire} from 'node:module'
import test from 'node:test'
import {fileURLToPath, pathToFileURL} from 'node:url'
import {checkCatalogs, keyLines} from './message-catalogs.mjs'
import {trackedCatalogs, unregisteredCatalogs} from './message-catalog-owners.mjs'

// The `messageformat` the renderer SDK formats with, to generate a pseudo-locale from an English catalog.
const sdk = createRequire(new URL('../../packages/renderers/sdk/package.json', import.meta.url))
const {parseMessage, stringifyMessage} = await import(pathToFileURL(sdk.resolve('messageformat')).href)

const english = {
  file: 'en.json',
  messages: {
    'fold.closed':
      '.input {$count :integer}\n.match $count\none {{{$count} unchanged {$noun :kit:noun count=$count}}}\n* {{{$count} unchanged {$noun :kit:noun count=$count}}}',
    'path.reach': '{#code}{$source}{/code} reaches {$path :kit:list item=code separator=| → |}',
    'status.added': 'Added',
    '/presentation/noun': {forms: {one: 'workflow', other: 'workflows'}},
  },
}

const checked = catalogs => checkCatalogs({owner: 'kit', english, catalogs})
const catalog = (messages, text = '') => ({file: 'fr.json', messages, lines: keyLines(text)})

/** A pattern's text accented, its placeholders and markup kept. */
const pseudoPattern = pattern =>
  pattern.map(part => (typeof part === 'string' ? part.replaceAll(/[a-z]/gu, letter => `${letter}\u0301`) : part))

/** `source` in a pseudo-locale: each pattern's text rewritten, its declarations, selectors, placeholders and markup kept. */
function pseudo(source) {
  const message = parseMessage(source)
  if (message.type === 'select') {
    return stringifyMessage({...message, variants: message.variants.map(variant => ({...variant, value: pseudoPattern(variant.value)}))})
  } else {
    return stringifyMessage({...message, pattern: pseudoPattern(message.pattern)})
  }
}

test('a message a translation lacks is reported as falling back to English, and is not an error', () => {
  const {errors, report} = checked({fr: catalog({'status.added': 'Ajouté'})})
  assert.deepEqual(errors, [])
  assert.deepEqual(report.locales, [
    {locale: 'fr', file: 'fr.json', translated: 1, share: 1 / 4, fallbacks: ['fold.closed', 'path.reach', '/presentation/noun']},
  ])
})

test('a translation whose arguments differ from its English is an error, reported at its line', () => {
  const {errors, report} = checked({fr: catalog({'path.reach': '{$source} atteint {$target}'}, '{\n  "path.reach": "…"\n}\n')})
  assert.deepEqual(errors, [
    {file: 'fr.json', line: 2, message: "kit: fr's path.reach takes $source, $target where its English takes $path, $source"},
  ])
  assert.ok(report.locales[0]?.fallbacks.includes('path.reach'))
})

test('a pseudo-locale generated from the English is complete', () => {
  const words = Object.fromEntries(
    Object.entries(english.messages).map(([id, value]) => [id, typeof value === 'string' ? pseudo(value) : value]),
  )
  assert.notEqual(words['fold.closed'], english.messages['fold.closed'])
  assert.deepEqual(checked({'en-XA': catalog(words)}), {
    errors: [],
    report: {owner: 'kit', messages: 4, locales: [{locale: 'en-XA', file: 'fr.json', translated: 4, share: 1, fallbacks: []}]},
  })
  // The CLI's catalog, whose messages match, declare and mark up the most.
  const cli = JSON.parse(readFileSync(new URL('../../packages/cli/messages/en.json', import.meta.url), 'utf8'))
  const pseudoCli = Object.fromEntries(Object.entries(cli).map(([id, source]) => [id, pseudo(source)]))
  const {errors, report} = checkCatalogs({owner: 'cli', english: {file: 'en.json', messages: cli}, catalogs: {'en-XA': catalog(pseudoCli)}})
  assert.deepEqual(errors, [])
  assert.equal(report.locales[0]?.share, 1)
})

test('an ID its English lacks, a translation that is not MessageFormat 2 and a noun without other are errors', () => {
  const {errors} = checked({
    fr: catalog({
      'status.addded': 'Ajouté',
      'status.added': '{$oops',
      '/presentation/noun': {forms: {one: 'flux'}},
    }),
  })
  const messages = errors.map(error => error.message)
  assert.equal(messages.length, 3)
  assert.equal(messages[0], "kit: fr words status.addded, which its English doesn't have")
  assert.match(messages[1] ?? '', /^kit: fr's status\.added isn't MessageFormat 2: /u)
  assert.equal(messages[2], "kit: fr's /presentation/noun is a noun without its other form (forms.other)")
})

test("an English message that is not MessageFormat 2 is an error at the English's file", () => {
  const {errors} = checkCatalogs({owner: 'cli', english: {file: 'en.json', messages: {'cli.broken': 'A {$b'}}, catalogs: {}})
  assert.equal(errors.length, 1)
  assert.match(errors[0]?.message ?? '', /^cli: the English of cli\.broken isn't MessageFormat 2/u)
})

test('a blank translation falls back to English, as a view takes it, unless blank means something for that ID', () => {
  const blanks = {fr: catalog({'status.added': '  '})}
  assert.deepEqual(checked(blanks).errors, [])
  assert.ok(checked(blanks).report.locales[0].fallbacks.includes('status.added'))
  const allowed = checkCatalogs({owner: 'kit', english, catalogs: blanks, blankable: ['status.added']})
  assert.ok(!allowed.report.locales[0].fallbacks.includes('status.added'))
})

test("a regional catalog's gaps its language's catalog words don't fall back to English", () => {
  const {report} = checked({
    fr: catalog({'status.added': 'Ajouté'}),
    'fr-CA': {file: 'fr-CA.json', messages: {'/presentation/noun': {forms: {one: 'flux', other: 'flux'}}}},
  })
  const canadian = report.locales.find(locale => locale.locale === 'fr-CA')
  assert.deepEqual(canadian.fallbacks, ['fold.closed', 'path.reach'])
  // The shorter locale reads only its own chain: `fr` doesn't borrow `fr-CA`'s noun.
  assert.ok(report.locales.find(locale => locale.locale === 'fr').fallbacks.includes('/presentation/noun'))
})

test('every message catalog in the repository belongs to a registered owner, and one that no owner registers is an error', () => {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  assert.deepEqual(unregisteredCatalogs(trackedCatalogs(root)), [])
  assert.deepEqual(unregisteredCatalogs(['packages/new/messages/en.json']), [
    {
      file: 'packages/new/messages/en.json',
      message: 'a catalog no owner in tools/scripts/message-catalog-owners.mjs registers, so nothing checks it',
    },
  ])
})
