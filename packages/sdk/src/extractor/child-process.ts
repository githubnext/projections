// A failed child process, as a failure's summary says it (failure.ts): how it ended, and nothing it was given or wrote
// (docs/contracts/extractors.md#failures-and-warnings).
import {A_COMMAND, MAX_FAILURE_ERRORS, NODE_REFUSED, REFUSED_VALUE_CODES} from './constants.ts'
import {isError} from './errors.ts'

/** What reading a property gives when its getter throws. */
const UNREADABLE = Symbol('unreadable')

/** `value`'s property `key`, or `UNREADABLE` when reading it throws. */
function property(value: object, key: string): unknown {
  try {
    return Reflect.get(value, key)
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
 * What a child process that failed (`execFileSync`, `execSync`, `spawnSync`'s or `execFile`'s error) says: how it ended,
 * never its program, its command line or what it wrote. Those can hold a token, and the summary is shared beyond the
 * run's log, which keeps the whole error. Its program isn't named either: Node's error doesn't say whether a shell ran
 * the command, so its command line can't be told from an argument list, and Projections never parses one
 * (.decisions/0033-no-shell-string-parsing.md). One whose shape can't be read whole is taken for a failed child process.
 * Node's error refusing a value it was given, before a child process starts or anywhere else, repeats the value, so it
 * says only its code. Undefined for any other value.
 */
export function toolFailure(thrown: unknown): string | undefined {
  if (errorLike(thrown) !== true || !isError(thrown)) return undefined
  const [output, pid, status, cmd, spawnargs, code, signal] = ['output', 'pid', 'status', 'cmd', 'spawnargs', 'code', 'signal'].map(key =>
    property(thrown, key),
  )
  if (typeof code === 'string' && REFUSED_VALUE_CODES.has(code)) return `${NODE_REFUSED} (${code})`
  const [outputs, argv] = [output, spawnargs].map(list)
  const unreadable = [output, pid, status, cmd, spawnargs, outputs, argv].includes(UNREADABLE)
  // A synchronous call's error has the process's output and ID; an asynchronous one's has its command line.
  const synchronous = outputs === true && pid !== undefined && status !== undefined
  if (!unreadable && !synchronous && typeof cmd !== 'string' && argv !== true) return undefined
  const ended = typeof status === 'number' ? status : code
  if (typeof ended === 'number') return `${A_COMMAND} exited with exit code ${ended}`
  if (typeof signal === 'string') return `${A_COMMAND} was stopped by ${signal}`
  return `${A_COMMAND} failed`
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
    // A thrown array, or one among the errors or causes, holds errors too: read as far as the bound.
    const array = like ? false : list(at)
    if (array === UNREADABLE) return unfinished
    if (array) {
      try {
        const items: unknown[] = Array.isArray(at) ? at : []
        for (const each of items) if (!queue(each)) return unfinished
      } catch {
        return unfinished
      }
      continue
    }
    if (!like) continue
    const errors = property(at, 'errors')
    const cause = property(at, 'cause')
    if (errors === UNREADABLE || cause === UNREADABLE) return unfinished
    try {
      // A cause can be an array of errors too. Each is read as far as the bound, never whole first: an iterator can be
      // endless.
      if (list(errors) === UNREADABLE || list(cause) === UNREADABLE) return unfinished
      const held: unknown[] = Array.isArray(errors) ? errors : []
      const causes: unknown[] = Array.isArray(cause) ? cause : [cause]
      for (const each of held) if (!queue(each)) return unfinished
      for (const each of causes) {
        if (each !== undefined && !queue(each)) return unfinished
      }
    } catch {
      return unfinished
    }
  }
  return {tool: undefined, complete: true}
}
