// A failure's summary (docs/contracts/extractors.md#failures-and-warnings): what an error the extractor didn't report
// with `fail` says where others read it, only in the SDK's words (.decisions/0034-failure-summaries-are-the-sdks-words.md),
// which report.ts writes as the failure report.
import {toolFailure} from './child-process.ts'
import {MAX_FAILURE_CAUSES, MAX_SUMMARY_CHARS, WHITE_SPACE} from './constants.ts'
import {errorMessage, isError} from './errors.ts'
import {say} from './messages.ts'
import {shared, type Summaries} from './shared.ts'
import {stageWords} from './stage-failure.ts'
import {toolWords} from './tool-error.ts'

/**
 * `text` when it has at most `MAX_SUMMARY_CHARS` characters, else at most that many of them followed by an ellipsis, as
 * the Rust SDK cuts a summary, so a failure report stays well inside the runner's bound. A cut inside a word keeps none
 * of that word: a URL cut before its `@host` would keep credentials no redaction can recognise. A word ends where the
 * runner's redaction ends a URL ({@link WHITE_SPACE}).
 */
function bounded(text: string): string {
  const characters = Array.from(text)
  if (characters.length <= MAX_SUMMARY_CHARS) return text
  let end = MAX_SUMMARY_CHARS
  while (end > 0 && !WHITE_SPACE.test(characters[end] ?? ' ')) end--
  return `${characters.slice(0, end).join('').trimEnd()}…`
}

/** `summary` led by `purpose`, the author's words for what the extractor was doing, when there is one; bounded. */
function led(purpose: string | undefined, summary: string): string {
  return bounded(purpose === undefined ? summary : `${purpose} failed: ${summary}`)
}

/** An error's cause, or none when it can't be read: the chain ends there. */
function causeOf(thrown: unknown): unknown {
  try {
    return isError(thrown) ? thrown.cause : undefined
  } catch {
    return undefined
  }
}

/** The error types JavaScript itself defines, which a failure's summary may name. */
const BUILT_IN_ERRORS = [TypeError, RangeError, SyntaxError, ReferenceError, EvalError, URIError, AggregateError] as const

/**
 * The type an error is (`TypeError`), as a failure's summary may say it: the nearest of JavaScript's own error types it
 * inherits from, by identity, else `Error`, never its `name`, which can be anything; nothing for anything else thrown.
 */
function typeOf(thrown: unknown): string | undefined {
  let error: boolean
  try {
    error = isError(thrown)
  } catch {
    return undefined
  }
  if (!error) return undefined
  try {
    return BUILT_IN_ERRORS.find(type => thrown instanceof type)?.name ?? 'Error'
  } catch {
    return 'Error'
  }
}

/**
 * What a failure report's summary shares of an error the extractor didn't report with `fail()`
 * (.decisions/0034-failure-summaries-are-the-sdks-words.md): `'sdk'`, only the SDK's words (the default), or
 * `'messages'`, the error's messages, its causes' outermost first, a failed child process still said only in the SDK's
 * words. Choosing `'messages'` designates your errors' messages for output, shared beyond the run's log (a pull request
 * comment, a CI artifact): you are responsible for none of them holding a tool's output or a secret. Either way the
 * whole error goes to stderr.
 */
export type {Summaries} from './shared.ts'

/** Makes a failure report's summary share what `chosen` says ({@link Summaries}): call it before reading the request. */
export function setSummaries(chosen: Summaries): void {
  // A caller without types can pass anything.
  const known: readonly string[] = ['sdk', 'messages']
  if (!known.includes(chosen)) throw new TypeError(`Summaries are 'sdk' or 'messages', not ${JSON.stringify(chosen)}`)
  // Every copy of the SDK in the process reports with it, whichever reads the request.
  shared.summaries = chosen
}

/**
 * What a thrown value says, for `'messages'` summaries: an error's message, a string itself, a number or the like as
 * written, anything else as JSON; nothing for a value that can't be read.
 */
function messageOf(thrown: unknown): string {
  try {
    if (isError(thrown)) return errorMessage(thrown)
    if (typeof thrown === 'string') return thrown
    if (typeof thrown === 'number' || typeof thrown === 'boolean' || typeof thrown === 'bigint') return `${thrown}`
    // String() rather than toString(): one a function overrides can return anything.
    if (typeof thrown === 'symbol' || typeof thrown === 'function') return String(thrown)
    const text: unknown = JSON.stringify(thrown)
    return typeof text === 'string' ? text : ''
  } catch {
    return ''
  }
}

/** What may separate a message's own words from its cause's message it repeats: white space and these marks. */
const SEPARATOR = /[\s:;,-]/u
/** The separators, and an opening parenthesis, that end a message's own words before a tool's whole message. */
const TRAILING_BEFORE_TOOL = /[\s:;,(-]+$/u
/** The separators that end a message's own words. */
const TRAILING_SEPARATORS = /[\s:;,-]+$/u

/**
 * `message` without its cause's message when it ends with it whole, after nothing or a separator (white space, `:`,
 * `;`, `,` or `-`): the chain says it next. What's left loses its trailing separators, and says nothing when none of it
 * remains. Words that only end as the cause's message does are the author's own.
 */
function ownWords(message: string, cause: unknown): string {
  const said = cause === undefined || cause === null ? '' : messageOf(cause).trim()
  if (!said || !message.endsWith(said)) return message
  const before = message.slice(0, -said.length)
  return before === '' || SEPARATOR.test(before.at(-1) ?? '') ? before.replace(TRAILING_SEPARATORS, '') : message
}

/** The whole message of the first tool the SDK's runner ran in `error`'s chain of causes, which ends with what it wrote. */
function toolMessageIn(error: unknown): string {
  const visited = new Set<unknown>()
  for (let at = error, depth = 0; at !== undefined && at !== null && depth < MAX_FAILURE_CAUSES && !visited.has(at); depth++) {
    visited.add(at)
    if (toolWords(at) !== undefined) return messageOf(at).trim()
    at = causeOf(at)
  }
  return ''
}

/**
 * `message` without `whole`, a failed tool's whole message: cut back to where it starts, at the message's start or after
 * `: ` or `(`, wherever it does, then without trailing separators. A message that quotes only part of what the tool
 * wrote is the author's own text.
 */
function withoutTool(message: string, whole: string): string {
  for (let at = whole ? message.indexOf(whole) : -1; at >= 0; at = message.indexOf(whole, at + 1)) {
    const before = message.slice(0, at)
    if (before === '' || before.endsWith(': ') || before.endsWith('(')) return before.replace(TRAILING_BEFORE_TOOL, '')
  }
  return message
}

/**
 * A failure's summary, in the SDK's words alone: which stages failed (`stageWords`), outermost first, then how a failed
 * child process ended (`toolFailure`), else the error's type. Never a message: one could repeat what a tool was given or
 * wrote, or a secret, and the summary is shared beyond the run's log, which keeps the whole error and which the runner's
 * summary points to. Report a reason you want shared with `fail`.
 */
export function failureSummary(error: unknown, chosen: Summaries = shared.summaries): string {
  // What a failed tool wrote, in its whole message, which no other message may share.
  const whole = chosen === 'messages' ? toolMessageIn(error) : ''
  const stages: string[] = []
  const said: string[] = []
  let type: string | undefined
  let at: unknown = error
  const visited = new Set<unknown>()
  for (let depth = 0; at !== undefined && at !== null && depth < MAX_FAILURE_CAUSES && !visited.has(at); depth++) {
    visited.add(at)
    const tool = toolFailure(at)
    // A failed child process says only how it ended; with messages shared, after the words around it. The purpose its
    // run was given leads either way.
    if (tool !== undefined) return led(toolWords(at)?.purpose, [...(chosen === 'messages' ? said : stages), tool].join(': '))
    const stage = stageWords(at)
    const cause = causeOf(at)
    if (stage === undefined) type ??= typeOf(at)
    else if (!stages.includes(stage)) stages.push(stage)
    const words = stage ?? withoutTool(ownWords(messageOf(at).trim(), visited.has(cause) ? undefined : cause), whole)
    if (words && !said.includes(words)) said.push(words)
    at = cause
  }
  if (chosen === 'messages') return said.length ? bounded(said.join(': ')) : say('extractorFailed')
  const failed = stages.pop() ?? say('extractorFailed')
  return bounded([...stages, type === undefined ? failed : `${failed} with ${type}`].join(': '))
}
