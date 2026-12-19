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

/**
 * What a child process that failed (`execFileSync`, `execSync`, `spawnSync`'s or `execFile`'s error) says: its program
 * and how it ended, as the Rust SDK's `Failure` says, never its command line or what it wrote. Those can hold a token,
 * and the summary is shared beyond the run's log, which keeps the whole error. Undefined for any other value.
 */
export function toolFailure(thrown: unknown): string | undefined {
  try {
    if (!isError(thrown)) return undefined
    const failed = thrown as Error & {
      output?: unknown
      pid?: unknown
      cmd?: unknown
      spawnargs?: unknown
      path?: unknown
      status?: unknown
      code?: unknown
      signal?: unknown
    }
    // A synchronous call's error has the process's output and ID; an asynchronous one's has its command line.
    const synchronous = Array.isArray(failed.output) && 'pid' in failed && 'status' in failed
    if (!synchronous && typeof failed.cmd !== 'string' && !Array.isArray(failed.spawnargs)) return undefined
    const message = errorMessage(failed)
    const programs = [failed.path, Array.isArray(failed.spawnargs) ? failed.spawnargs[0] : undefined].map(program =>
      typeof program === 'string' ? program.trim() : undefined,
    )
    const commandLines = [
      typeof failed.cmd === 'string' ? failed.cmd : undefined,
      message.startsWith(COMMAND_FAILED) ? message.slice(COMMAND_FAILED.length).split('\n')[0] : undefined,
    ].map(commandLine => (commandLine === undefined ? undefined : programOf(commandLine)))
    const named = [...programs, ...commandLines].find(name => name !== undefined && name.length > 0) ?? 'A command'
    const status = typeof failed.status === 'number' ? failed.status : failed.code
    if (typeof status === 'number') return `${named} exited with exit code ${status}`
    if (typeof failed.signal === 'string') return `${named} was stopped by ${failed.signal}`
    return `${named} failed`
  } catch {
    return undefined
  }
}

/**
 * The errors an error holds: an `AggregateError`'s `errors`, then its `cause`; none when they can't be read, which
 * nothing can find behind.
 */
function heldBy(thrown: unknown): unknown[] {
  try {
    if (!isError(thrown)) return []
    const errors: unknown = (thrown as {errors?: unknown}).errors
    return [...(Array.isArray(errors) ? errors : []), ...(thrown.cause === undefined ? [] : [thrown.cause])]
  } catch {
    return []
  }
}

/**
 * The first failed child process `error` holds, through causes and an `AggregateError`'s errors, and whether the search
 * finished within `MAX_FAILURE_ERRORS` errors: past that, one may be held unseen.
 */
export function heldTool(error: unknown): {tool: unknown; complete: boolean} {
  const seen = new Set<unknown>()
  const pending: unknown[] = [error]
  while (pending.length > 0) {
    const at = pending.shift()
    if (at === undefined || at === null || seen.has(at)) continue
    seen.add(at)
    if (seen.size > MAX_FAILURE_ERRORS) return {tool: undefined, complete: false}
    if (toolFailure(at) !== undefined) return {tool: at, complete: true}
    pending.push(...heldBy(at))
  }
  return {tool: undefined, complete: true}
}
