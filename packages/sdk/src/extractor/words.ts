// A failure's summary as messages of the extractor SDKs' English catalog (decision 0119): each an ID of
// packages/extractors/sdk/messages/en.json and its arguments, which every SDK emits alike for the same failure, beside
// the summary's English, which this SDK writes as it always has: it formats no catalog
// (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md). The messages are kept in one registry for the
// process, under a registered symbol, as a stage's or a tool's failure's words are (stage-failure.ts, tool-error.ts): a
// copy of this module knows them too.
import {MAX_SUMMARY_CHARS, MAX_WORDS, WHITE_SPACE} from './constants.ts'

/**
 * An argument of a failure's message: text (a name, a path), or a whole number (an exit code, a byte count), which the
 * catalog's message formats (`{$code :integer useGrouping=never}`, `{$written :kit:bytes}`), never text a number is
 * written in.
 */
export type FailureArgument = string | number

/** One message of a failure's words: its ID in the SDKs' catalog (`sdk.tool-exited`) and its arguments. */
export interface FailureMessage {
  readonly id: string
  readonly args: Readonly<Record<string, FailureArgument>>
}

/** The messages a failure's summary says, shown in order: `failure` beside the summary in a failure report. */
export type FailureWords = readonly FailureMessage[]

/** An extractor that ended with an error the SDK has no other words for. */
export const EXTRACTOR_FAILED = 'sdk.extractor-failed'
/** What the extractor was doing when a tool its runner ran failed, in its author's words (`purpose`). */
export const PURPOSE_FAILED = 'sdk.purpose-failed'

/** The message `id` with `args`. */
export const sdkMessage = (id: string, args: Readonly<Record<string, FailureArgument>> = {}): FailureMessage => ({id, args})

/** How a signal stopped a process, as `sdk.tool-stopped` and `sdk.command-stopped` take it: by its name, else unnamed. */
export const stoppedArgs = (named: string | undefined): Readonly<Record<string, string>> =>
  named === undefined ? {by: 'unnamed'} : {by: 'name', signal: named}

/** Each message whose summary also says the error's type, by the message without it. */
const WITH_TYPE: Readonly<Record<string, string>> = {
  [EXTRACTOR_FAILED]: 'sdk.extractor-failed-with-type',
  'sdk.stage-failed': 'sdk.stage-failed-with-type',
}

/** `said`, which ends a summary, also saying the error's `type` (`TypeError`) when there is one. */
export function withType(said: FailureMessage | undefined, type: string | undefined): FailureMessage | undefined {
  if (said === undefined || type === undefined) return said
  const typed = WITH_TYPE[said.id]
  if (typed === undefined) return undefined
  return sdkMessage(typed, {...said.args, type})
}

/**
 * `text` when it has at most `MAX_SUMMARY_CHARS` characters, else at most that many of them followed by an ellipsis, as
 * the Rust SDK cuts a summary, so a failure report stays well inside the runner's bound. A cut inside a word keeps none
 * of that word: a URL cut before its `@host` would keep credentials no redaction can recognise. A word ends where the
 * runner's redaction ends a URL ({@link WHITE_SPACE}).
 */
export function bounded(text: string): string {
  const characters = Array.from(text)
  if (characters.length <= MAX_SUMMARY_CHARS) return text
  let end = MAX_SUMMARY_CHARS
  while (end > 0 && !WHITE_SPACE.test(characters[end] ?? ' ')) end--
  return `${characters.slice(0, end).join('').trimEnd()}…`
}

/** `arg` bounded as a summary is when it is text; a number as it is. */
const boundedArgument = (arg: FailureArgument): FailureArgument => (typeof arg === 'string' ? bounded(arg) : arg)

/** `said` with each text argument bounded as a summary is, so the words never take a report past the runner's bound. */
const boundedMessage = (said: FailureMessage): FailureMessage =>
  sdkMessage(said.id, Object.fromEntries(Object.entries(said.args).map(([name, arg]) => [name, boundedArgument(arg)])))

/**
 * `parts` as a failure's words, each argument {@link bounded}: none when there are more than {@link MAX_WORDS}, or a part
 * has none, as a summary partly in other words has none.
 */
export function wordsOf(parts: readonly (FailureMessage | undefined)[]): FailureWords | undefined {
  const known = parts.filter(part => part !== undefined)
  if (known.length !== parts.length || known.length === 0 || known.length > MAX_WORDS) return undefined
  else return known.map(boundedMessage)
}

/** The registry's key on `globalThis`. */
const REGISTRY = Symbol.for('githubnext.projections.extractor.failureMessages')

/** The errors the SDK raised, each with its words as a message. */
interface Registry {
  readonly get: (failure: object) => unknown
  readonly set: (failure: object, said: FailureMessage) => void
}

/** Whether `value` is a registry, as another copy of this module made it. */
const isRegistry = (value: unknown): value is Registry =>
  typeof value === 'object' &&
  value !== null &&
  'get' in value &&
  typeof value.get === 'function' &&
  'set' in value &&
  typeof value.set === 'function'

/** The process's registry: another copy of this module's, or a new one. */
function registry(): Registry {
  const found: unknown = Reflect.get(globalThis, REGISTRY)
  if (isRegistry(found)) return found
  const raised = new WeakMap<object, FailureMessage>()
  const made: Registry = Object.freeze({
    get: (failure: object) => raised.get(failure),
    set: (failure: object, said: FailureMessage) => void raised.set(failure, said),
  })
  Object.defineProperty(globalThis, REGISTRY, {value: made, enumerable: false, writable: false, configurable: false})
  return made
}

const raised = registry()

/** Records that the SDK raised `failure` saying `said`. */
export function recordSaid(failure: object, said: FailureMessage): void {
  raised.set(failure, said)
}

/** Whether `value` is a message's argument: text, or a whole number. */
const isArgument = (value: unknown): value is FailureArgument => typeof value === 'string' || Number.isSafeInteger(value)

/** Whether `value` is a message, as any copy of this module records one. */
const isMessage = (value: unknown): value is FailureMessage =>
  typeof value === 'object' &&
  value !== null &&
  'id' in value &&
  typeof value.id === 'string' &&
  'args' in value &&
  typeof value.args === 'object' &&
  value.args !== null &&
  Object.values(value.args).every(isArgument)

/** What the SDK raised `value` saying, as a message: undefined for any other value. */
export function saidOf(value: unknown): FailureMessage | undefined {
  const said: unknown = typeof value === 'object' && value !== null ? raised.get(value) : undefined
  return isMessage(said) ? said : undefined
}
