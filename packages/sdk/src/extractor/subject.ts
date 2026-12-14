// What an extractor found of its subject, what the projection describes (a workflow, a manifest, a schema file):
// `request.subjectExists()` and `request.subjectMatches()` record each anchor they check, and `extraction()` reports
// the result as `presence` and `missingInputs`. The Python module and the Rust SDK (`Context::subject_exists`) do the
// same, and packages/schemas/fixtures/extractor-helpers.json holds the helpers to it.
import {AsyncLocalStorage} from 'node:async_hooks'
import {quoted} from './messages.ts'

/** Whether `value` is an array of strings, as `missingInputs` is: anything else is left for the runner to report. */
function isStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every(item => typeof item === 'string')
}

/** UTF-8 byte order, as the Rust SDK and Python sort paths. */
export function byBytes(a: string, b: string): number {
  return Buffer.compare(Buffer.from(a), Buffer.from(b))
}

const freshSubject = () => ({checked: false, found: false, missing: new Set<string>()})
const defaultSubject = freshSubject()
const subjects = new AsyncLocalStorage<ReturnType<typeof freshSubject>>()
const currentSubject = () => subjects.getStore() ?? defaultSubject

/** Run an extraction with subject observations isolated across asynchronous callbacks. @internal */
export function withFreshSubject<T>(callback: () => T): T {
  return subjects.run(freshSubject(), callback)
}

/**
 * An anchor as the extraction names it: without a leading `./` or a trailing `/`; `""` for the project itself, which
 * only a path anchor (`glob: false`) may name.
 */
export function anchorName(anchor: unknown, {glob = false} = {}): string {
  const invalid = () => new TypeError(`An anchor of the subject is a nonempty project-relative path or glob, not ${quoted(anchor)}`)
  if (typeof anchor !== 'string' || !anchor.trim()) throw invalid()
  if (anchor.startsWith('/') || anchor.split('/').includes('..')) {
    throw new RangeError(`The anchor ${quoted(anchor)} isn't within the project; name it relative to the project`)
  }
  let start = 0
  while (anchor.startsWith('./', start)) start += 2
  let end = anchor.length
  while (end > start && anchor[end - 1] === '/') end--
  const name = anchor.slice(start, end)
  if (name === '.' || !name) {
    if (glob) throw invalid()
    return ''
  }
  return name
}

/** Records that the anchor `name` of the subject exists, or doesn't. */
export function recordAnchor(name: string, exists: boolean): void {
  const subject = currentSubject()
  subject.checked = true
  subject.found ||= exists
  if (!exists) subject.missing.add(name)
}

/** `pattern`, in the Rust SDK's glob grammar: `*` within a segment, `**` across them, `**\/` any folders, `?` one character. */
export function globExpression(pattern: string): RegExp {
  let source = '^'
  for (let index = 0; index < pattern.length; index++) {
    const character = pattern.charAt(index)
    if (character === '*' && pattern[index + 1] === '*') {
      index++
      if (pattern[index + 1] === '/') {
        index++
        source += '(?:.*/)?'
      } else source += '.*'
    } else if (character === '*') source += '[^/]*'
    else if (character === '?') source += '[^/]'
    else source += character.replace(/[\\^$.*+?()[\]{}|/]/gu, '\\$&')
  }
  return new RegExp(`${source}$`, 'u')
}

/**
 * `document` with what the extractor found of its subject: the anchors it lacks added to `missingInputs` (their union
 * with those it gives, in byte order), and, when it checked any and `document` doesn't report `presence` itself,
 * `presence`: `absent` when none exists, else `present`. A `missingInputs` that isn't an array of strings is left as
 * given, for the runner to report. Fails when none exists but `document` has items: an absent subject has none.
 */
export function withSubject(document: Record<string, unknown>): Record<string, unknown> {
  const subject = currentSubject()
  if (subject.missing.size) {
    const given = document.missingInputs
    if (given === undefined || isStrings(given)) {
      document.missingInputs = [...new Set([...(given ?? []), ...subject.missing])].toSorted(byBytes)
    }
  }
  if (subject.checked && document.presence === undefined) {
    const items = [document.entities, document.relationships].some(list => Array.isArray(list) && list.length > 0)
    if (!subject.found && items) {
      throw new Error(
        `None of the extractor's subject exists at the revision (${[...subject.missing].toSorted(byBytes).join(', ')}), ` +
          'but its extraction has items; return none when its subject is absent',
      )
    }
    document.presence = subject.found ? 'present' : 'absent'
  }
  return document
}
