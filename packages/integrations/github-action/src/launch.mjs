// Projections' own code starts programs only through one place per language, so a run lists what our code started. In
// the Action's scripts this module is that place: every program a step's script starts (the CLI, curl, gh, cargo, Node
// for the install) starts here, recorded with its purpose, the program, the directory it runs in and how it ended, and
// each is a line in the step's log when it ends. The list is an audit trail of our own code, not a guarantee: programs
// those programs start, and third-party libraries that start processes internally, are invisible to it. No dependencies.
import {spawn, spawnSync} from 'node:child_process'
import path from 'node:path'

/**
 * @typedef {object} Started
 * @property {string} program The program as it was given: a path, or a name looked up on `PATH`.
 * @property {string} purpose What the script was doing by starting it.
 * @property {string} directory The directory it ran in.
 * @property {'running' | 'exited' | 'ended' | 'stopped' | 'not-started'} outcome How it ended, if it has.
 * @property {number} [exitCode] Its exit status, when it exited.
 * @property {string} [reason] Why it ended or couldn't start, when it didn't exit.
 */

/** @type {Started[]} */
const record = []

/** What this script has started, oldest first. */
export function started() {
  return record
}

/** @param {Started} entry */
function ending(entry) {
  if (entry.outcome === 'exited') return `exited ${entry.exitCode}`
  else if (entry.outcome === 'not-started') return `not started: ${entry.reason}`
  else return entry.reason ?? 'ended'
}

/**
 * A start of `program` for `purpose` in `directory` (this process's when absent), recorded as running.
 * @param {string} purpose
 * @param {string} program
 * @param {string | URL | undefined} directory
 */
function recordStart(purpose, program, directory) {
  /** @type {Started} */
  const entry = {program, purpose, directory: path.resolve(directory === undefined ? '.' : String(directory)), outcome: 'running'}
  record.push(entry)
  return entry
}

/**
 * `text` kept to one line of the log, as a workflow command's data is: a line break in a path can't start a line the
 * runner would read as a workflow command.
 * @param {string} text
 */
function oneLine(text) {
  return text.replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')
}

/**
 * Says how `entry` ended, once, in the record and the log.
 * @param {Started} entry
 * @param {Partial<Started>} ended
 */
function settle(entry, ended) {
  if (entry.outcome !== 'running') return
  Object.assign(entry, ended)
  console.log(oneLine(`${entry.purpose}: ${entry.program} in ${entry.directory}, ${ending(entry)}`))
}

/**
 * How a process ended: its exit `status`, else the `signal` that ended it.
 * @param {number | null} status
 * @param {string | null} signal
 * @returns {Partial<Started>}
 */
function endingOf(status, signal) {
  if (status !== null) return {outcome: 'exited', exitCode: status}
  else return {outcome: 'ended', reason: `ended by ${signal ?? 'a signal'}`}
}

/**
 * Runs `program` with `args` as `spawnSync` does, recorded (see the module's comment).
 * @param {string} purpose What the script is doing by starting it, in a few words.
 * @param {string} program
 * @param {readonly string[]} args
 * @param {import('node:child_process').SpawnSyncOptions} [options]
 */
export function launchSync(purpose, program, args, options = {}) {
  const entry = recordStart(purpose, program, options.cwd)
  const result = spawnSync(program, args, options)
  // A program that didn't start has no process; one Node stopped (its output over `maxBuffer`, its `timeout` passed)
  // has no exit status, and the error saying why.
  if (result.error && !result.pid) settle(entry, {outcome: 'not-started', reason: result.error.message})
  else if (result.error && result.status === null) settle(entry, {outcome: 'stopped', reason: `stopped: ${result.error.message}`})
  else settle(entry, endingOf(result.status, result.signal))
  return result
}

/**
 * Starts `program` with `args` as `spawn` does, recorded (see the module's comment).
 * @param {string} purpose What the script is doing by starting it, in a few words.
 * @param {string} program
 * @param {readonly string[]} args
 * @param {import('node:child_process').SpawnOptions} [options]
 */
export function launch(purpose, program, args, options = {}) {
  const entry = recordStart(purpose, program, options.cwd)
  const child = spawn(program, args, options)
  child.once('exit', (status, signal) => settle(entry, endingOf(status, signal)))
  // A program that couldn't start has no process; an error after it started is the caller's to handle.
  child.once('error', error => {
    if (child.pid === undefined) settle(entry, {outcome: 'not-started', reason: error.message})
  })
  return child
}
