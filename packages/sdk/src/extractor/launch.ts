// The TypeScript and Python SDKs (and the Node and Python helpers) start programs through one recorded place each, so a
// run lists what that code started. In the TypeScript SDK this module is that place: the tool runner (`request.run`), the SDK's own Git and the built-ins
// written with it start their programs through `launchSync` and `launchFileSync`, and a worker that keeps a program
// running starts it with `WORKER_LAUNCH`. Each start is recorded (`started()`), and when the runner asks
// (`PROJECTIONS_REPORT_STARTED=1`) the extractor reports the record beside its extraction or failure report as
// `started` (docs/contracts/extractor-started.md), which the runner adds to its own. The record is an audit trail of our
// own code, not a guarantee: what those programs start, and what third-party libraries start internally, is invisible
// to it.
import {
  type ExecFileSyncOptions,
  type ExecFileSyncOptionsWithBufferEncoding,
  type ExecFileSyncOptionsWithStringEncoding,
  type SpawnSyncOptions,
  type SpawnSyncOptionsWithBufferEncoding,
  type SpawnSyncOptionsWithStringEncoding,
  type SpawnSyncReturns,
  execFileSync,
  spawnSync,
} from 'node:child_process'
import {resolve} from 'node:path'
import {MAX_STARTED, MAX_STARTED_FIELD_CHARS} from './constants.ts'
import {type Started, shared} from './shared.ts'

export type {Started} from './shared.ts'

/**
 * The variable the runner sets, to `1`, when it reads `started` beside the extraction or failure report: without it, an
 * extractor reports nothing, as a runner that doesn't read the name would reject it.
 */
export const REPORT_STARTED = 'PROJECTIONS_REPORT_STARTED'

/** What a launch takes besides Node's own options: why it starts the program, in a few words. */
export interface Launching {
  /** What the code is doing by starting it (`'Reading the revision with Git'`), which the record keeps. */
  readonly purpose?: string | undefined
}

/** `text`, cut to `MAX_STARTED_FIELD_CHARS` characters with an ellipsis. */
function cut(text: string): string {
  const characters = Array.from(text)
  return characters.length > MAX_STARTED_FIELD_CHARS ? `${characters.slice(0, MAX_STARTED_FIELD_CHARS).join('')}\u2026` : text
}

/** The process's record of its starts, which every copy of the SDK shares. */
function record(): Started[] {
  return (shared.started ??= [])
}

/** How a process that started said it ended: `status` when it exited, else the signal that ended it. */
type Ending = Pick<Started, 'outcome' | 'exitCode' | 'reason'>

/** A start the code that made it may say the end of. */
export class Start {
  readonly #entry: Started

  constructor(entry: Started) {
    this.#entry = entry
  }

  /** It exited with `code`, or a signal (`signal`) ended it. */
  ended(code: number | null, signal?: string | null): void {
    this.#set(endingOf(code, signal))
  }

  /** The code that started it stopped it (it wrote too much, ran too long or wasn't needed any more). */
  stopped(): void {
    this.#set({outcome: 'stopped'})
  }

  /** It couldn't start, for `reason`. */
  notStarted(reason: string): void {
    this.#set({outcome: 'not-started', reason: cut(reason)})
  }

  /** Whether it is still recorded as running: nothing has said how it ended. */
  get running(): boolean {
    return this.#entry.outcome === 'running'
  }

  #set(ending: Ending): void {
    delete this.#entry.exitCode
    delete this.#entry.reason
    Object.assign(this.#entry, ending)
  }
}

/** How a process ended with exit `code`, or by `signal` when it has none. */
function endingOf(code: number | null, signal: string | null | undefined): Ending {
  if (code !== null) return {outcome: 'exited', exitCode: code}
  else return {outcome: 'ended', reason: `ended by ${signal ?? 'a signal'}`}
}

/**
 * Records a start of `program` for `purpose` in `directory` (this process's when absent, and relative to it when
 * relative), running until its handle says otherwise. For a program a worker started with `WORKER_LAUNCH`, which can't
 * reach this process's record; everything else starts with `launchSync` or `launchFileSync`, which record it.
 */
export function recordStart(program: string, purpose: string | undefined, directory: string | URL | undefined): Start {
  const spoken = purpose?.trim()
  const entry: Started = {
    program: cut(program),
    ...(spoken ? {purpose: cut(spoken)} : {}),
    directory: cut(resolve(directory === undefined ? '.' : directory.toString())),
    outcome: 'running',
  }
  const starts = record()
  starts.push(entry)
  if (starts.length > MAX_STARTED) starts.splice(0, starts.length - MAX_STARTED)
  return new Start(entry)
}

/** What `ran`, a finished `spawnSync` or the error of a failed `execFileSync`, says of how the start went. */
function settle(start: Start, ran: {error?: Error | undefined; pid?: number; status?: number | null; signal?: string | null}): void {
  // A program that didn't start has no process; one Node stopped (its output over `maxBuffer`, its `timeout` passed)
  // has no exit status, and the error saying why.
  if (ran.error && (ran.pid === undefined || ran.pid === 0)) start.notStarted(ran.error.message)
  else if (typeof ran.status === 'number') start.ended(ran.status)
  else if (ran.error) start.stopped()
  else start.ended(null, ran.signal)
}

/** The error `thrown` by a failed `execFileSync`, as `settle` reads it: not-started when it isn't one. */
function failedRun(thrown: unknown): Parameters<typeof settle>[1] {
  if (typeof thrown !== 'object' || thrown === null) return {error: new Error(String(thrown))}
  const {pid, status, signal} = thrown as {pid?: unknown; status?: unknown; signal?: unknown}
  return {
    error: thrown instanceof Error ? thrown : new Error('The program failed without an error'),
    ...(typeof pid === 'number' ? {pid} : {}),
    status: typeof status === 'number' ? status : null,
    signal: typeof signal === 'string' ? signal : null,
  }
}

/** `options` without what only a launch reads. */
function nodeOptions<T extends Launching>(options: T): Omit<T, 'purpose'> {
  const {purpose: _purpose, ...rest} = options
  return rest
}

/**
 * Runs `program` with `args` as `spawnSync` does, recorded with its purpose, the directory it ran in and how it ended.
 * Run a tool with `request.run` instead: it checks trust, gives it its environment and bounds its output.
 */
export function launchSync(
  program: string,
  args: readonly string[],
  options: Launching & SpawnSyncOptionsWithStringEncoding,
): SpawnSyncReturns<string>
export function launchSync(
  program: string,
  args: readonly string[],
  options?: Launching & SpawnSyncOptionsWithBufferEncoding,
): SpawnSyncReturns<Buffer>
export function launchSync(
  program: string,
  args: readonly string[],
  options: Launching & SpawnSyncOptions = {},
): SpawnSyncReturns<string | Buffer> {
  const start = recordStart(program, options.purpose, options.cwd)
  const ran = spawnSync(program, args, nodeOptions(options))
  settle(start, ran)
  return ran
}

/**
 * Runs `program` with `args` as `execFileSync` does, returning its stdout and throwing its error when it fails, recorded
 * with its purpose, the directory it ran in and how it ended.
 */
export function launchFileSync(program: string, args: readonly string[], options: Launching & ExecFileSyncOptionsWithStringEncoding): string
export function launchFileSync(
  program: string,
  args: readonly string[],
  options?: Launching & ExecFileSyncOptionsWithBufferEncoding,
): Buffer
export function launchFileSync(program: string, args: readonly string[], options: Launching & ExecFileSyncOptions = {}): string | Buffer {
  const start = recordStart(program, options.purpose, options.cwd)
  try {
    const output = execFileSync(program, args, nodeOptions(options))
    start.ended(0)
    return output
  } catch (error) {
    settle(start, failedRun(error))
    throw error
  }
}

/**
 * The source of `launchInWorker(program, args, options)`, for a worker evaluated from text, which can't import this
 * module: it starts `program` as `spawn` does. The thread that made the worker records the start (`recordStart`) and
 * says how it ended, from what the worker tells it.
 */
export const WORKER_LAUNCH = String.raw`const launchInWorker = (program, args, options) => require('node:child_process').spawn(program, args, options)`

/** The programs this process started, oldest first: at most `MAX_STARTED`, the latest. */
export function started(): readonly Started[] {
  return record().map(entry => ({...entry}))
}

/** Whether the runner asked for `started`: `PROJECTIONS_REPORT_STARTED` is `1`. */
export function reportingStarted(): boolean {
  return process.env[REPORT_STARTED] === '1'
}

/**
 * `document` (an extraction or a failure report) with `started`, the programs this process started, when the runner
 * asks for them; without it, as it is, as a runner that doesn't ask would reject the name.
 */
export function withStarted<T extends object>(document: T): T | (T & {started: readonly Started[]}) {
  const starts = started()
  if (!reportingStarted() || starts.length === 0) return document
  else return {...document, started: starts}
}
