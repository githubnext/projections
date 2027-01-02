// Checks every owner's message catalogs in this repository (message-catalogs.mjs): errors as `path:line: message`,
// then the report, each language's messages that fall back to English. Exits 1 on an error.
// Usage: node tools/scripts/check-message-catalogs.mjs [--json]
import {existsSync, readdirSync, readFileSync} from 'node:fs'
import {basename, dirname, join} from 'node:path'
import {fileURLToPath, pathToFileURL} from 'node:url'
import {checkCatalogs, keyLines, reportLines} from './message-catalogs.mjs'
import {owners, trackedCatalogs, unregisteredCatalogs} from './message-catalog-owners.mjs'

const root = fileURLToPath(new URL('../../', import.meta.url))
const {isLocaleTag} = await import(new URL('../../packages/renderers/sdk/dist/presentation.js', import.meta.url).href)

/** The English of a JSON owner's catalogs. */
const englishFile = 'en.json'

/** The errors found reading the files, before any message is checked. */
const readErrors = []

const built = source => source.replace(/\/src\//u, '/dist/').replace(/\.tsx?$/u, '.js')

/** A module's build, imported; undefined, with an error, when it isn't built. */
async function imported(source) {
  const path = join(root, built(source))
  if (existsSync(path)) return import(pathToFileURL(path).href)
  readErrors.push({file: source, message: `${built(source)} isn't built: npm run tools -- build ${source.split('/src/')[0]}`})
  return undefined
}

/** The catalog a translation module exports, its only export, or undefined with an error. */
function onlyExport(source, exports) {
  const values = Object.values(exports)
  const [catalog] = values
  if (values.length === 1 && typeof catalog === 'object' && catalog !== null && !Array.isArray(catalog)) return catalog
  readErrors.push({file: source, message: 'a translation module exports one catalog, and only that'})
  return undefined
}

/** The locale a catalog's file name says (`fr` for `messages.fr.ts` or `fr.json`), or undefined with an error. */
function localeOf(file, tag) {
  if (isLocaleTag(tag)) return tag
  readErrors.push({file, message: `${tag} isn't a BCP 47 locale tag, which a catalog is named after`})
  return undefined
}

/** A module owner's catalogs: its English export, and each translation module beside it. */
async function moduleCatalogs({module, english}) {
  const englishModule = await imported(module)
  const directory = dirname(module)
  const stem = basename(module).replace(/\.tsx?$/u, '')
  const catalogs = {}
  for (const name of readdirSync(join(root, directory)).toSorted()) {
    const tag = new RegExp(`^${stem}\\.(.+)\\.tsx?$`, 'u').exec(name)?.[1]
    const source = `${directory}/${name}`
    const locale = tag === undefined ? undefined : localeOf(source, tag)
    const exports = locale === undefined ? undefined : await imported(source)
    const messages = exports && onlyExport(source, exports)
    if (locale !== undefined && messages) catalogs[locale] = sourceCatalog(source, messages)
  }
  if (englishModule && !(english in englishModule)) readErrors.push({file: module, message: `has no export ${english}, its English`})
  return {english: sourceCatalog(module, englishModule?.[english] ?? {}), catalogs}
}

/** A catalog read from its source file, whose lines say where each ID is. */
function sourceCatalog(file, messages) {
  return {file, messages, lines: keyLines(readFileSync(join(root, file), 'utf8'))}
}

/** A JSON catalog, or undefined with an error when it isn't JSON. */
function jsonCatalog(file) {
  const text = readFileSync(join(root, file), 'utf8')
  let messages
  try {
    messages = JSON.parse(text)
  } catch (error) {
    readErrors.push({file, message: `isn't JSON: ${error instanceof Error ? error.message : String(error)}`})
    return undefined
  }
  // A catalog is an object of messages by ID: anything else (null, a list, a value) is reported, never read as one.
  if (typeof messages !== 'object' || messages === null || Array.isArray(messages)) {
    readErrors.push({file, message: 'must be an object of messages by ID'})
    return undefined
  }
  return {file, messages, lines: keyLines(text)}
}

/** A directory owner's catalogs: `en.json`, and each other locale's file. */
function directoryCatalogs({directory}) {
  const catalogs = {}
  for (const name of readdirSync(join(root, directory)).toSorted()) {
    const file = `${directory}/${name}`
    const locale = name.endsWith('.json') && name !== englishFile ? localeOf(file, name.replace(/\.json$/u, '')) : undefined
    const catalog = locale === undefined ? undefined : jsonCatalog(file)
    if (locale !== undefined && catalog) catalogs[locale] = catalog
  }
  const english = existsSync(join(root, directory, englishFile)) ? jsonCatalog(`${directory}/${englishFile}`) : undefined
  if (!english) readErrors.push({file: directory, message: `has no English catalog, ${englishFile}`})
  return {english: english ?? {file: `${directory}/${englishFile}`, messages: {}}, catalogs}
}

const errors = unregisteredCatalogs(trackedCatalogs(root))
const reports = []
for (const owner of owners) {
  const read = owner.module ? await moduleCatalogs(owner) : directoryCatalogs(owner)
  const {errors: found, report} = checkCatalogs({owner: owner.owner, ...read, blankable: owner.blankable})
  errors.push(...found)
  reports.push(report)
}
if (process.argv.includes('--json')) {
  // For tools check: the errors and the report as data, which it shows as problems and warnings.
  console.log(JSON.stringify({errors: [...readErrors, ...errors], reports}))
} else {
  for (const {file, line, message} of [...readErrors, ...errors]) {
    console.log(line === undefined ? `${file}: ${message}` : `${file}:${line}: ${message}`)
  }
  for (const report of reports) console.log(reportLines(report).join('\n'))
}
if (readErrors.length || errors.length) process.exitCode = 1
