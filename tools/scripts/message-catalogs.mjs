// The completeness check of one owner's message catalogs (decision 0222; docs/design/proposals/internationalization.md,
// slice 6): its English and each translation, message by message. What fails the check is an error: an English message
// or a translation that isn't MessageFormat 2, a translation of an ID its English lacks, a translation that takes other
// arguments than its English, and a noun without its `other` form. A message a translation lacks isn't one, since each
// message falls back to English by design: the report says which do, and each language's share translated.
//
// Arguments are compared as the renderer SDK reads them (`messageArguments`), so it reads the SDK's build.

const {messageArguments} = await import(new URL('../../packages/renderers/sdk/dist/presentation.js', import.meta.url).href)

/** A value shaped as a noun: its forms by CLDR plural category, as a definition's catalogs word one. */
const isNoun = value => typeof value === 'object' && value !== null && !Array.isArray(value) && 'forms' in value

/** The arguments a message takes, said for a person: `$count, $noun`, or `no arguments`. */
function said(names) {
  if (!names.size) return 'no arguments'
  const sorted = [...names].toSorted()
  return sorted.map(name => `$${name}`).join(', ')
}

const sameArguments = (left, right) => left.size === right.size && [...left].every(name => right.has(name))

/** What a catalog's value is: a message and the arguments it takes, a noun, or a problem that fails the check. */
function reading(value) {
  if (typeof value === 'string') {
    try {
      return {kind: 'message', names: messageArguments(value)}
    } catch (error) {
      return {problem: `isn't MessageFormat 2: ${error instanceof Error ? error.message : String(error)}`}
    }
  } else if (isNoun(value) && typeof value.forms?.other === 'string') {
    return {kind: 'noun'}
  } else if (isNoun(value)) {
    return {problem: 'is a noun without its other form (forms.other)'}
  } else {
    return {problem: 'is neither a MessageFormat 2 message nor a noun'}
  }
}

/** Why a translation's reading doesn't match its English's, or undefined when it does. */
function mismatch(translation, english) {
  if (translation.kind !== english.kind) return `is a ${translation.kind} where its English is a ${english.kind}`
  else if (translation.kind === 'message' && !sameArguments(translation.names, english.names)) {
    return `takes ${said(translation.names)} where its English takes ${said(english.names)}`
  } else {
    return undefined
  }
}

/** What is wrong with a translation's `value` for `id`, or undefined; an English that is wrong is reported on its own. */
function translationProblem(english, readings, locale, id, value) {
  if (!Object.hasOwn(english.messages, id)) return `${locale} words ${id}, which its English doesn't have`
  const read = reading(value)
  const englishReading = readings.get(id)
  const wrong = englishReading && !read.problem && mismatch(read, englishReading)
  if (read.problem) return `${locale}'s ${id} ${read.problem}`
  else if (wrong) return `${locale}'s ${id} ${wrong}`
  else return undefined
}

/** Where a catalog says `id`: its file, and the line when it is known. */
function location(catalog, id) {
  const line = catalog.lines?.get(id)
  return line === undefined ? {file: catalog.file} : {file: catalog.file, line}
}

/**
 * Checks one owner's catalogs: `english` and each of `catalogs` by BCP 47 locale, each `{file, messages, lines?}`,
 * `messages` a catalog's values by ID and `lines` the line that says each ID. Returns the errors, each
 * `{file, line?, message}`, and the report: for each locale, the IDs that fall back to English and the share translated.
 */
export function checkCatalogs({owner, english, catalogs}) {
  const errors = []
  const fail = (catalog, id, message) => errors.push({...location(catalog, id), message: `${owner}: ${message}`})
  const readings = new Map()
  for (const [id, value] of Object.entries(english.messages)) {
    const read = reading(value)
    if (read.problem) fail(english, id, `the English of ${id} ${read.problem}`)
    else readings.set(id, read)
  }
  const ids = Object.keys(english.messages)
  const locales = Object.entries(catalogs)
    .toSorted(([left], [right]) => left.localeCompare(right, 'en'))
    .map(([locale, catalog]) => {
      const wrong = new Set()
      for (const [id, value] of Object.entries(catalog.messages)) {
        const problem = translationProblem(english, readings, locale, id, value)
        if (problem) {
          fail(catalog, id, problem)
          wrong.add(id)
        }
      }
      // A translation with an error falls back to English, as it does when a view resolves it.
      const fallbacks = ids.filter(id => !Object.hasOwn(catalog.messages, id) || wrong.has(id))
      const translated = ids.length - fallbacks.length
      return {locale, file: catalog.file, translated, share: ids.length ? translated / ids.length : 1, fallbacks}
    })
  return {errors, report: {owner, messages: ids.length, locales}}
}

/** The line each key of a catalog's source starts on (`'status.added': …` or `"cli.limit": …`), by key. */
export function keyLines(text) {
  const lines = new Map()
  for (const [index, line] of text.split('\n').entries()) {
    const key = /^\s*(['"])(.+?)\1\s*:/u.exec(line)?.[2]
    if (key !== undefined && !lines.has(key)) lines.set(key, index + 1)
  }
  return lines
}

const percent = new Intl.NumberFormat('en', {style: 'percent', maximumFractionDigits: 0})

/** The report said for a person: each owner's messages, and for each of its languages what falls back to English. */
export function reportLines({owner, messages, locales}) {
  if (!locales.length) return [`${owner}: English only, messages: ${messages}`]
  const lines = [`${owner}: English, messages: ${messages}`]
  for (const {locale, translated, share, fallbacks} of locales) {
    lines.push(`  ${locale}: translated ${translated} of ${messages} (${percent.format(share)})`)
    for (const id of fallbacks) lines.push(`    falls back to English: ${id}`)
  }
  return lines
}
