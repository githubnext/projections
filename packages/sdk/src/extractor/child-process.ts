// A failed child process, as a failure's summary says it (failure.ts): its program and how it ended, and every line of
// what it was given or wrote, which no summary repeats (docs/contracts/extractors.md#failures-and-warnings).
import {COMMAND_FAILED, ENV_ASSIGNMENT, MAX_FAILURE_ERRORS, PLAIN_ASSIGNMENT, PLAIN_PROGRAM, SHELL_BLANKS} from './constants.ts'
import {errorMessage, isError} from './errors.ts'

/**
 * The program a command line runs: its first word past any plain `NAME=value` it sets first (`PLAIN_ASSIGNMENT`), and
 * only a plain name or path (`PLAIN_PROGRAM`), since shell syntax around it can hold a token. Undefined when that can't
 * be told safely.
 */
function programOf(commandLine: string): string | undefined {
  for (const word of commandLine.split(SHELL_BLANKS).filter(word => word.length > 0)) {
    if (!ENV_ASSIGNMENT.test(word)) return PLAIN_PROGRAM.test(word) ? word : undefined
    // A quoted or escaped value can run on past this word, so the words after it can't be told from it.
    if (!PLAIN_ASSIGNMENT.test(word)) return undefined
  }
  return undefined
}

/** What reading a property gives when its getter throws. */
const UNREADABLE = Symbol('unreadable')

/** `value`'s property `key`, or `UNREADABLE` when reading it throws. */
function property(value: object, key: string): unknown {
  try {
    return (value as Record<string, unknown>)[key]
  } catch {
    return UNREADABLE
  }
}

/** Whether `value` is an array, or `UNREADABLE` when that can't be asked, as of a revoked proxy. */
function list(value: unknown): boolean | typeof UNREADABLE {
  try {
    return Array.isArray(value)
  } catch {
    return UNREADABLE
  }
}

/** Whether `value` is an error, or `UNREADABLE` when that can't be asked, as of a revoked proxy. */
function errorLike(value: unknown): boolean | typeof UNREADABLE {
  try {
    return isError(value)
  } catch {
    return UNREADABLE
  }
}

/**
 * What a child process that failed (`execFileSync`, `execSync`, `spawnSync`'s or `execFile`'s error) says: its program
 * and how it ended, as the Rust SDK's `Failure` says, never its command line or what it wrote. Those can hold a token,
 * and the summary is shared beyond the run's log, which keeps the whole error. One whose shape can't be read whole is
 * taken for one, and says what can be read of it. Undefined for any other value.
 */
export function toolFailure(thrown: unknown): string | undefined {
  if (errorLike(thrown) !== true) return undefined
  const failed = thrown as Error
  const [output, pid, status, cmd, spawnargs, path, code, signal] = [
    'output',
    'pid',
    'status',
    'cmd',
    'spawnargs',
    'path',
    'code',
    'signal',
  ].map(key => property(failed, key))
  const [outputs, argv] = [output, spawnargs].map(list)
  const unreadable = [output, pid, status, cmd, spawnargs, outputs, argv].includes(UNREADABLE)
  // A synchronous call's error has the process's output and ID; an asynchronous one's has its command line.
  const synchronous = outputs === true && pid !== undefined && status !== undefined
  if (!unreadable && !synchronous && typeof cmd !== 'string' && argv !== true) return undefined
  const named = programNamed(failed, path, cmd) ?? 'A command'
  const ended = typeof status === 'number' ? status : code
  if (typeof ended === 'number') return `${named} exited with exit code ${ended}`
  if (typeof signal === 'string') return `${named} was stopped by ${signal}`
  return `${named} failed`
}

/** The program a failed child process ran, as far as its error says it safely. */
function programNamed(failed: Error, path: unknown, cmd: unknown): string | undefined {
  try {
    const message = errorMessage(failed)
    // Not spawnargs: a spawn's error holds its arguments there, not its program.
    const programs = [path].map(program => (typeof program === 'string' ? program.trim() : undefined))
    const commandLines = [
      typeof cmd === 'string' ? cmd : undefined,
      message.startsWith(COMMAND_FAILED) ? message.slice(COMMAND_FAILED.length).split('\n')[0] : undefined,
    ].map(commandLine => (commandLine === undefined ? undefined : programOf(commandLine)))
    return [...programs, ...commandLines].find(name => name !== undefined && name.length > 0)
  } catch {
    return undefined
  }
}

/**
 * The first failed child process `error` holds, through causes (an array of them too) and an `AggregateError`'s errors, and whether the search
 * finished: one may be held unseen past `MAX_FAILURE_ERRORS` errors, or behind an `errors` or `cause` that can't be read.
 */
export function heldTool(error: unknown): {tool: unknown; complete: boolean} {
  const unfinished = {tool: undefined, complete: false}
  const seen = new Set<unknown>()
  const pending: unknown[] = [error]
  const queue = (held: unknown) => {
    if (seen.size + pending.length >= MAX_FAILURE_ERRORS) return false
    pending.push(held)
    return true
  }
  while (pending.length > 0) {
    const at = pending.shift()
    if (at === undefined || at === null || seen.has(at)) continue
    seen.add(at)
    if (toolFailure(at) !== undefined) return {tool: at, complete: true}
    // One that can't be asked whether it's an error, as a revoked proxy can't, may be anything.
    const like = errorLike(at)
    if (like === UNREADABLE) return unfinished
    if (!like) continue
    const errors = property(at, 'errors')
    const cause = property(at, 'cause')
    if (errors === UNREADABLE || cause === UNREADABLE) return unfinished
    try {
      // A cause can be an array of errors too. A value that can't be asked whether it's one, a revoked proxy, holds
      // nothing anyone can reach.
      // Each read as far as the bound, never whole first: an iterator can be endless.
      const [many, causes] = [list(errors), list(cause)]
      if (many === UNREADABLE || causes === UNREADABLE) return unfinished
      for (const held of many ? (errors as unknown[]) : []) if (!queue(held)) return unfinished
      for (const held of causes ? (cause as unknown[]) : [cause]) {
        if (held !== undefined && !queue(held)) return unfinished
      }
    } catch {
      return unfinished
    }
  }
  return {tool: undefined, complete: true}
}
