// A failed child process, as a failure's summary says it (failure.ts): how it ended, and nothing it was given or wrote
// (docs/contracts/extractors.md#failures-and-warnings).
import {A_COMMAND} from './constants.ts'
import {isError} from './errors.ts'
import {signalName, stoppedBy, toolWords} from './tool-error.ts'
import {type FailureMessage, saidOf, sdkMessage, stoppedArgs} from './words.ts'

/** What a summary says of a failed tool: its words, and those words as the SDKs' message, when it has one. */
export interface ToolSaid {
  readonly words: string
  readonly said: FailureMessage | undefined
}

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
 * What a tool the SDK's runner ran says when it failed (`ToolError`): which tool and how, in the SDK's words. What a
 * child process that failed (`execFileSync`, `execSync`, `spawnSync`'s or `execFile`'s error) says: how it ended,
 * in the SDK's own words, never its program, its command line or what it wrote. Its program isn't named: Node's error
 * doesn't say whether a shell ran the command, so its command line can't be told from an argument list, and Projections
 * never parses one (.decisions/0033-no-shell-string-parsing.md). Undefined for any other value, which a summary gives by
 * its type alone.
 */
export function toolFailure(thrown: unknown): ToolSaid | undefined {
  // A tool the SDK's own runner ran is named: the runner was given an argument list.
  const ran = toolWords(thrown)?.words
  if (ran !== undefined) return {words: ran, said: saidOf(thrown)}
  if (errorLike(thrown) !== true || !isError(thrown)) return undefined
  const [output, pid, status, cmd, spawnargs, code, signal] = ['output', 'pid', 'status', 'cmd', 'spawnargs', 'code', 'signal'].map(key =>
    property(thrown, key),
  )
  const [outputs, argv] = [output, spawnargs].map(list)
  // A synchronous call's error has the process's output and ID; an asynchronous one's has its command line.
  const synchronous = outputs === true && pid !== undefined && status !== undefined
  if (!synchronous && typeof cmd !== 'string' && argv !== true) return undefined
  const ended = typeof status === 'number' ? status : code
  if (typeof ended === 'number' && Number.isSafeInteger(ended)) {
    return {words: `${A_COMMAND} exited with exit code ${ended}`, said: sdkMessage('sdk.command-exited', {code: String(ended)})}
  }
  // Only a signal Node knows is named: the property could hold anything, and is `''` for one Node can't name.
  if (typeof signal === 'string') {
    return {
      words: `${A_COMMAND} was stopped by ${stoppedBy(signal)}`,
      said: sdkMessage('sdk.command-stopped', stoppedArgs(signalName(signal))),
    }
  }
  return {words: `${A_COMMAND} failed`, said: sdkMessage('sdk.command-failed')}
}
