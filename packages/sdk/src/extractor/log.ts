// An uncaught error as the run's log shows it: all of it, its causes included, which a failure's summary points to.
import {inspect} from 'node:util'
import {MAX_FAILURE_CAUSES} from './constants.ts'

/**
 * A thrown value as the log shows it, or nothing when showing it throws: whole, every cause however deep and every
 * string however long, so a URL isn't cut before the `@host` the runner's redaction needs to find its password.
 */
export function shown(thrown: unknown): string {
  try {
    // An error's own inspector could hide, or throw away, what it says.
    const text = inspect(thrown, {customInspect: false, depth: Infinity, maxArrayLength: Infinity, maxStringLength: Infinity})
    if (text) return text
  } catch {
    // What can still be read follows.
  }
  return said(thrown)
}

/** What `thrown` and its causes say, each read guarded: its stack, else its message, else its text. */
function said(thrown: unknown): string {
  const lines: string[] = []
  const visited = new Set<unknown>()
  let at = thrown
  for (let depth = 0; at !== undefined && at !== null && depth < MAX_FAILURE_CAUSES && !visited.has(at); depth++) {
    visited.add(at)
    lines.push(textOf(at))
    at = property(at, 'cause')
  }
  return lines.filter(Boolean).join('\n[cause] ')
}

/** `value`'s property `key`, or nothing when reading it throws. */
function property(value: unknown, key: string): unknown {
  try {
    return typeof value === 'object' && value !== null ? Reflect.get(value, key) : undefined
  } catch {
    return undefined
  }
}

/** What one thrown value says for the log: its stack, else its message, else its text. */
function textOf(value: unknown): string {
  const stack = property(value, 'stack')
  if (typeof stack === 'string' && stack) return stack
  const message = property(value, 'message')
  if (typeof message === 'string' && message) return message
  try {
    return String(value)
  } catch {
    return ''
  }
}
