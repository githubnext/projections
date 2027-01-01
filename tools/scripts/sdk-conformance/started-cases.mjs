// How the conformance runner (../sdk-conformance.mjs) judges a started case: the exit status and the `started` the
// extractor reported beside its document, each program by its file name and each directory relative to the revision's
// root, as any SDK on any machine finds them differently.
import {basename, relative, sep} from 'node:path'
import {isDeepStrictEqual} from 'node:util'

/** The outcomes that carry a `reason`, whose words are each SDK's and its system's. */
const REASONED = new Set(['ended', 'not-started'])

/** `start` as the case compares it, or why it can't be: its program's file name, its directory from `root`, no reason. */
function comparable(start, root) {
  if (typeof start !== 'object' || start === null) return {why: `a start that isn't an object: ${JSON.stringify(start)}`}
  const {program, directory, reason, ...rest} = start
  if (typeof program !== 'string' || program === '') return {why: `a start without a program: ${JSON.stringify(start)}`}
  if (REASONED.has(start.outcome) && (typeof reason !== 'string' || reason.trim() === '')) {
    return {why: `a start that ${start.outcome} without a reason: ${JSON.stringify(start)}`}
  }
  const compared = {program: basename(program.replaceAll('\\', '/')), ...rest}
  if (directory !== undefined) compared.directory = relative(root, directory).split(sep).join('/') || '.'
  return {compared}
}

/** A started case's verdict on `answer`, `{exit, document}`: undefined when it is what the case expects. */
export function startedVerdict(testCase, answer) {
  const {exit, document} = answer.value ?? {}
  if (typeof document !== 'object' || document === null) return `expected the document the extractor wrote, got ${JSON.stringify(answer)}`
  const root = testCase.stdin.repository.root
  const reported = document.started === undefined ? [] : document.started
  if (!Array.isArray(reported)) return `expected started to be an array, got ${JSON.stringify(document.started)}`
  const starts = []
  for (const start of reported) {
    const {compared, why} = comparable(start, root)
    if (why) return why
    starts.push(compared)
  }
  const got = document.started === undefined ? {exit} : {exit, started: starts}
  if (isDeepStrictEqual(got, testCase.expected)) return undefined
  else return `expected ${JSON.stringify(testCase.expected)}, got ${JSON.stringify(got)}`
}
