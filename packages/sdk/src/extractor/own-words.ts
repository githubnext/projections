// What a failure's summary (failure.ts) keeps of a message when messages are shared: its own words, never its cause's
// message it repeats, nor a failed tool's whole message, which ends with what the tool wrote.
import {MAX_FAILURE_CAUSES} from './constants.ts'
import {errorMessage, isError} from './errors.ts'
import {toolWords} from './tool-error.ts'

/** An error's cause, or none when it can't be read: the chain ends there. */
export function causeOf(thrown: unknown): unknown {
  try {
    return isError(thrown) ? thrown.cause : undefined
  } catch {
    return undefined
  }
}

/**
 * What a thrown value says, for `'messages'` summaries: an error's message, a string itself, a number or the like as
 * written, anything else as JSON; nothing for a value that can't be read.
 */
export function messageOf(thrown: unknown): string {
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
export function ownWords(message: string, cause: unknown): string {
  const said = cause === undefined || cause === null ? '' : messageOf(cause).trim()
  if (!said || !message.endsWith(said)) return message
  const before = message.slice(0, -said.length)
  return before === '' || SEPARATOR.test(before.at(-1) ?? '') ? before.replace(TRAILING_SEPARATORS, '') : message
}

/** The whole message of the first tool the SDK's runner ran in `error`'s chain of causes, which ends with what it wrote. */
export function toolMessageIn(error: unknown): string {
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
export function withoutTool(message: string, whole: string): string {
  for (let at = whole ? message.indexOf(whole) : -1; at >= 0; at = message.indexOf(whole, at + 1)) {
    const before = message.slice(0, at)
    if (before === '' || before.endsWith(': ') || before.endsWith('(')) return before.replace(TRAILING_BEFORE_TOOL, '')
  }
  return message
}
