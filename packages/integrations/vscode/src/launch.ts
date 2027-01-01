// Projections' own code starts programs only through one place per language, so a run lists what our code started. In
// this extension this module is that place: the backend (`projections serve --stdio`) and New Projection's
// `projections init` start here, each recorded with its purpose, the program, the directory it runs in and how it
// ended, and written to the Projections output channel when it ends. The record is an audit trail of our own code, not a
// guarantee: programs those programs start, and third-party extensions and libraries that start processes internally,
// are invisible to it.
import {execFile, spawn, type ChildProcess, type ExecFileOptions, type SpawnOptions} from 'node:child_process'
import {resolve} from 'node:path'
import {maxStarted} from './constants.ts'

/** One program this extension started. */
export interface Started {
  /** The program as it was given: a path, or a name looked up on `PATH`. */
  program: string
  /** What the extension was doing by starting it. */
  purpose: string
  /** The directory it ran in. */
  directory: string
  /** Whether it is still running, exited (`exitCode`), was ended by a signal, or couldn't start (`reason`). */
  outcome: 'running' | 'exited' | 'ended' | 'not-started'
  exitCode?: number
  reason?: string
}

/** Where a start's line goes: the Projections output channel. */
export type LaunchLog = (line: string) => void

const record: Started[] = []

/** What this extension has started in this window, oldest first (at most `maxStarted`). */
export function started(): readonly Started[] {
  return record
}

/** What a start's line says of how it ended. */
function ending(entry: Started): string {
  if (entry.outcome === 'exited') return `exited ${entry.exitCode}`
  else if (entry.outcome === 'not-started') return `not started: ${entry.reason}`
  else return entry.reason ?? 'ended'
}

/** Records `child`, started from `program` for `purpose` in `directory`, and writes its line to `log` when it ends. */
function recorded(child: ChildProcess, program: string, purpose: string, directory: string, log: LaunchLog): ChildProcess {
  const entry: Started = {program, purpose, directory, outcome: 'running'}
  record.push(entry)
  if (record.length > maxStarted) record.splice(0, record.length - maxStarted)
  const settle = (ended: Partial<Started>) => {
    if (entry.outcome !== 'running') return
    Object.assign(entry, ended)
    log(`${purpose}: ${program} in ${directory}, ${ending(entry)}`)
  }
  child.once('exit', (code, signal) =>
    settle(code === null ? {outcome: 'ended', reason: `ended by ${signal ?? 'a signal'}`} : {outcome: 'exited', exitCode: code}),
  )
  // A program that couldn't start has no process; an error after it started is the caller's to handle.
  child.once('error', error => {
    if (child.pid === undefined) settle({outcome: 'not-started', reason: error.message})
  })
  return child
}

/** Starts `program` with `args` as `spawn` does, recorded (see the module's comment). */
export function launch(
  purpose: string,
  program: string,
  args: readonly string[],
  options: SpawnOptions & {cwd: string},
  log: LaunchLog,
): ChildProcess {
  return recorded(spawn(program, args, options), program, purpose, resolve(options.cwd), log)
}

/** Runs `program` with `args` as `execFile` does, recorded (see the module's comment). */
export function launchFile(
  purpose: string,
  program: string,
  args: readonly string[],
  options: ExecFileOptions & {cwd: string},
  log: LaunchLog,
  done: (error: Error | null, stdout: string, stderr: string) => void,
): ChildProcess {
  const child = execFile(program, args, {...options, encoding: 'utf8'}, (error, stdout, stderr) => done(error, stdout, stderr))
  return recorded(child, program, purpose, resolve(options.cwd), log)
}
