// The failures family's verdict on a report's `words` (decision 0119): the summary as messages of the extractor SDKs'
// English catalog, which a viewer words in their language, so they must say exactly what the summary says.
import {readFileSync} from 'node:fs'

/** The extractor SDKs' English catalog, every ID a report's words may name. */
const CATALOG = JSON.parse(readFileSync(new URL('../../../packages/extractors/sdk/messages/en.json', import.meta.url), 'utf8'))

/**
 * The renderer SDK's formatter, which words a catalog's messages as viewers see them, or why it can't be loaded (it
 * isn't built yet).
 */
const formatter = await import('../../../packages/renderers/sdk/dist/presentation.js').then(
  presentation => ({presentation}),
  error => ({failed: error instanceof Error ? error.message : String(error)}),
)

/** What joins a summary's messages, as every SDK joins their English. */
const JOINED = ': '

/** Whether `value` is an object, as JSON writes one: never an array or null. */
const isObject = value => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * The bounds within which the SDKs' report reader keeps a failure's words, and past which it drops them all
 * (packages/extractors/sdk/src/report/structured.rs): so many messages, an ID's characters, a message's arguments, an
 * argument name's characters, and a list argument's items.
 */
export const READER_BOUNDS = {words: 4, idChars: 128, args: 32, argNameChars: 64, listItems: 32}

/** A message ID's shape, as the reader takes it: its producer, a dot and a kebab-case name, in lowercase ASCII. */
const messageId = /^[a-z][a-z0-9-]*(?:\.[a-z0-9-]+)+$/u

/** Whether `value` is an argument a report's reader takes: text, a whole number, or a list of at most so many texts. */
const isArgument = value =>
  typeof value === 'string' ||
  Number.isSafeInteger(value) ||
  (Array.isArray(value) && value.length <= READER_BOUNDS.listItems && value.every(item => typeof item === 'string'))

/** Whether `name` names an argument as the reader takes it: nonblank, and at most so many characters. */
const isArgumentName = name => name.length > 0 && [...name].length <= READER_BOUNDS.argNameChars

/** Whether `args` are a message's arguments as the reader takes them: at most so many, each named and readable. */
const areArguments = args =>
  isObject(args) &&
  Object.keys(args).length <= READER_BOUNDS.args &&
  Object.entries(args).every(([name, value]) => isArgumentName(name) && isArgument(value))

/** Whether `value` is a message, as a report's reader takes one: an ID of its shape and length, and its arguments. */
const isMessage = value =>
  isObject(value) &&
  typeof value.id === 'string' &&
  value.id.length <= READER_BOUNDS.idChars &&
  messageId.test(value.id) &&
  areArguments(value.args)

/**
 * Why a report's `words` fail `testCase`: words beside a summary a `worded: false` case says isn't the SDK's own, none
 * beside one a `worded: true` case says is, or words that don't say the summary (`wordsMismatch`).
 */
export function wordsVerdict(testCase, words, summary) {
  if (words === undefined) {
    return testCase.worded === true ? `expected the SDK's words beside its summary ${JSON.stringify(summary)}, got none` : undefined
  } else if (testCase.worded === false) {
    return `expected no words beside a summary that isn't the SDK's own, got ${JSON.stringify(words)}`
  } else {
    return wordsMismatch(words, summary)
  }
}

/** Why `words` don't say `summary`: not a list of messages, an ID the catalog hasn't, or English other than the summary. */
export function wordsMismatch(words, summary) {
  if (!Array.isArray(words) || words.length === 0 || words.length > READER_BOUNDS.words || !words.every(isMessage)) {
    return `expected the summary's words to be a nonempty list of messages, got ${JSON.stringify(words)}`
  }
  const unknown = words.filter(({id}) => !Object.hasOwn(CATALOG, id)).map(({id}) => id)
  if (unknown.length > 0) return `the summary's words name messages the SDKs' catalog hasn't: ${unknown.join(', ')}`
  if (formatter.failed !== undefined) {
    return `the summary's words can't be said without the renderer SDK's formatter (npm run tools -- build packages/renderers/sdk): ${formatter.failed}`
  }
  const said = words.map(({id, args}) => formatter.presentation.formatMessage(CATALOG[id], 'en', args, {isolate: false})).join(JOINED)
  if (said !== summary) return `expected the summary's words to say ${JSON.stringify(summary)}, they say ${JSON.stringify(said)}`
  return undefined
}
