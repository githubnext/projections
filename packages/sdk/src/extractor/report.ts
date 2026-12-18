// What an extractor reports besides its extraction (docs/contracts/extractors.md#failures-and-warnings): `warn()`
// reports something about the examined revision without failing, written beside the extraction as one of its
// `warnings`; `fail()` ends the extractor with why it failed, as a failure report on stdout, so the runner names that
// rather than guessing from stderr. The Python module, Rust SDK and Go SDK report the same shapes.
import {writeSync} from 'node:fs'
import {MAX_WARNINGS} from './constants.ts'
import {PROTOCOL_VERSION} from './constants/contract.generated.ts'
import {described, isObject, quoted, say} from './messages.ts'

export {MAX_WARNINGS} from './constants.ts'

/**
 * A message about the examined revision, located where the extractor knows where: the file (relative to the project,
 * `/`-separated), the line and column (from 1) in it, and the tool's code for it (`TS2353`, `CS0246`).
 */
export interface Diagnostic {
  readonly message: string
  readonly path?: string | undefined
  readonly line?: number | undefined
  readonly column?: number | undefined
  readonly code?: string | undefined
}

const reported: Diagnostic[] = []

/** A diagnostic's optional text field, `name`, checked. */
function optionalText(label: string, name: string, field: unknown): string | undefined {
  if (field === undefined) return undefined
  if (typeof field !== 'string') throw new TypeError(say('diagnosticFieldNotString', {label, field: name, value: quoted(field)}))
  return field
}

/** A diagnostic's optional position field, `name` (a line or column, from 1), checked. */
function optionalPosition(label: string, name: string, field: unknown): number | undefined {
  if (field === undefined) return undefined
  if (typeof field !== 'number' || !Number.isInteger(field) || field < 1) {
    throw new TypeError(say('diagnosticFieldNotPositive', {label, field: name, value: quoted(field)}))
  }
  return field
}

/** `given` checked and without its unset fields: a message (a string is one), and a location and code if it has them. */
function diagnostic(given: Diagnostic | string, label: string): Diagnostic {
  const value: unknown = typeof given === 'string' ? {message: given} : given
  if (!isObject(value)) throw new TypeError(say('diagnosticNotObject', {label, kind: described(value)}))
  const {message} = value
  if (typeof message !== 'string' || !message.trim()) {
    throw new TypeError(say('diagnosticNeedsMessage', {label, message: quoted(message ?? null)}))
  }
  const path = optionalText(label, 'path', value.path)
  const line = optionalPosition(label, 'line', value.line)
  const column = optionalPosition(label, 'column', value.column)
  const code = optionalText(label, 'code', value.code)
  return {
    message,
    ...(path === undefined ? {} : {path}),
    ...(line === undefined ? {} : {line}),
    ...(column === undefined ? {} : {column}),
    ...(code === undefined ? {} : {code}),
  }
}

/** `src/app.ts:924 TS2353: Object literal …`: its location, its code and its message, as much of them as it has. */
export function diagnosticText({message, path, line, column, code}: Diagnostic): string {
  const location =
    path === undefined ? undefined : [path, line, line === undefined ? undefined : column].filter(part => part !== undefined).join(':')
  if (location !== undefined && code !== undefined) return `${location} ${code}: ${message}`
  if (location !== undefined) return `${location}: ${message}`
  if (code !== undefined) return `${code}: ${message}`
  return message
}

/**
 * Reports `warning` about the examined revision without failing: `result()` writes it beside the extraction, among
 * its `warnings`, which the runner records with the saved extraction's limitations; it is also written to stderr. A
 * string is a message without a location. At most {@link MAX_WARNINGS} are kept.
 */
export function warn(warning: Diagnostic | string): void {
  const checked = diagnostic(warning, 'A warning')
  process.stderr.write(`warning: ${diagnosticText(checked)}\n`)
  if (reported.length < MAX_WARNINGS) reported.push(checked)
}

/** The warnings reported so far, for `result()`. */
export const warnings = (): readonly Diagnostic[] => reported

/**
 * Ends the extractor because it failed for `summary`, the first error it found being `first` (a string is one without
 * a location): writes the failure report to stdout, with the warnings reported so far, and the failure to stderr, and
 * exits with status 1. The runner then names that error as the reason, rather than a line of stderr.
 */
export function fail(summary: string, first?: Diagnostic | string): never {
  if (typeof summary !== 'string' || !summary.trim()) {
    throw new TypeError(say('failNeedsSummary', {function: 'fail()', summary: quoted(summary)}))
  }
  const located = first === undefined ? undefined : diagnostic(first, 'The first error')
  const report = {
    protocolVersion: PROTOCOL_VERSION,
    failure: {summary, ...(located ? {first: located} : {})},
    ...(reported.length ? {warnings: reported} : {}),
  }
  // Written at once: the process exits next.
  writeSync(1, JSON.stringify(report))
  const stop = /[.!?:]$/u.test(summary) ? '' : '.'
  writeSync(2, `error: ${located ? `${summary}${stop} First: ${diagnosticText(located)}` : summary}\n`)
  process.exit(1)
}
