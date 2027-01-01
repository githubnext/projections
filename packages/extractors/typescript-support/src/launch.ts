// The TypeScript and Python SDKs (and the Node and Python helpers) start programs through one recorded place each, so a
// run lists what that code started. The helper is a program of its own, which can't import the SDK (it bundles the SDK's source for the built-ins' entries
// alone), so this is its place: it starts Git with `launchFileSync`, recording each start in the record every copy of
// the SDK in the process shares (packages/sdk/src/extractor/shared.ts and launch.ts), so the SDK's starts and its own are
// one list; `withStarted` reports it beside the helper's extraction or failure report when the extractor that runs it
// asks (docs/contracts/extractor-started.md). An audit trail of our own code, not a guarantee.
import {type ExecFileSyncOptionsWithBufferEncoding, execFileSync} from 'node:child_process'
import {resolve} from 'node:path'
import {MAX_STARTED, MAX_STARTED_FIELD_CHARS} from './constants.ts'

/** Where every copy of the SDK finds the process's shared state, whose `started` is the record. */
const SHARED = Symbol.for('githubnext.projections.extractor.shared')

/** The variable the extractor that runs the helper sets, to `1`, when it reads `started`. */
const REPORT_STARTED = 'PROJECTIONS_REPORT_STARTED'

/** One program started, as `started` carries it. */
interface Started {
  program: string
  purpose?: string
  directory?: string
  outcome: 'running' | 'exited' | 'ended' | 'stopped' | 'not-started'
  exitCode?: number
  reason?: string
}

/** `text`, cut to `MAX_STARTED_FIELD_CHARS` characters with an ellipsis. */
function cut(text: string): string {
  const characters = Array.from(text)
  return characters.length > MAX_STARTED_FIELD_CHARS ? `${characters.slice(0, MAX_STARTED_FIELD_CHARS).join('')}\u2026` : text
}

/** Whether `value` is the record, as a copy of the SDK made it. */
const isRecord = (value: unknown): value is Started[] => Array.isArray(value)

/** The process's shared state: a copy of the SDK's, or one made as the SDK makes it when no copy has yet. */
function sharedState(): object {
  const found: unknown = Reflect.get(globalThis, SHARED)
  if (typeof found === 'object' && found !== null) return found
  const made = {stdout: undefined, summaries: 'sdk'}
  Object.defineProperty(globalThis, SHARED, {value: made, enumerable: false, writable: false, configurable: false})
  return made
}

/** The process's record of its starts, the shared state's. */
function record(): Started[] {
  const shared = sharedState()
  const found: unknown = Reflect.get(shared, 'started')
  if (isRecord(found)) return found
  const made: Started[] = []
  Reflect.set(shared, 'started', made)
  return made
}

/** How `thrown`, the error of a failed `execFileSync`, says the start went. */
function failed(thrown: unknown): Pick<Started, 'outcome' | 'exitCode' | 'reason'> {
  const {pid, status, message} = (typeof thrown === 'object' && thrown !== null ? thrown : {}) as {
    pid?: unknown
    status?: unknown
    message?: unknown
  }
  const said = typeof message === 'string' ? message : 'It did not start'
  if (typeof pid !== 'number' || pid === 0) return {outcome: 'not-started', reason: cut(said)}
  else if (typeof status === 'number') return {outcome: 'exited', exitCode: status}
  else return {outcome: 'stopped'}
}

/**
 * Runs `program` with `args` as `execFileSync` does, returning its stdout and throwing its error when it fails, recorded
 * with `purpose`, the directory it ran in and how it ended.
 */
export function launchFileSync(
  program: string,
  args: readonly string[],
  options: ExecFileSyncOptionsWithBufferEncoding & {purpose: string},
): Buffer {
  const {purpose, ...node} = options
  const entry: Started = {
    program: cut(program),
    purpose: cut(purpose),
    directory: cut(resolve(node.cwd === undefined ? '.' : node.cwd.toString())),
    outcome: 'running',
  }
  const starts = record()
  starts.push(entry)
  if (starts.length > MAX_STARTED) starts.splice(0, starts.length - MAX_STARTED)
  try {
    const output = execFileSync(program, args, node)
    Object.assign(entry, {outcome: 'exited', exitCode: 0})
    return output
  } catch (error) {
    Object.assign(entry, failed(error))
    throw error
  }
}

/** `document` with `started` when the extractor that runs the helper asks for it and there is any; else as it is. */
export function withStarted<T extends object>(document: T): T | (T & {started: readonly Started[]}) {
  const starts = record().map(entry => ({...entry}))
  if (process.env[REPORT_STARTED] !== '1' || starts.length === 0) return document
  else return {...document, started: starts}
}
