// A failure's summary (docs/contracts/extractors.md#failures-and-warnings): what an error the extractor didn't catch
// says, its causes' messages joined as the other SDKs join them, which report.ts writes as the failure report.
import {isNativeError} from 'node:util/types'
import {
  COMMAND_FAILED,
  ENV_ASSIGNMENT,
  MAX_FAILURE_CAUSES,
  MAX_SUMMARY_CHARS,
  PLAIN_ASSIGNMENT,
  PLAIN_PROGRAM,
  SHELL_BLANKS,
  WHITE_SPACE,
} from './constants.ts'
import {say} from './messages.ts'

/** Whether `thrown` is an error, made in this realm or another, such as a `node:vm` context's. */
export const isError = (thrown: unknown): thrown is Error => isNativeError(thrown) || thrown instanceof Error

/**
 * `text` when it has at most `MAX_SUMMARY_CHARS` characters, else at most that many of them followed by an ellipsis, as
 * the Rust SDK cuts a summary, so a failure report stays well inside the runner's bound. A cut inside a word keeps none
 * of that word: a URL cut before its `@host` would keep credentials no redaction can recognise. A word ends where the
 * runner's redaction ends a URL ({@link WHITE_SPACE}).
 */
function bounded(text: string): string {
  const characters = Array.from(text)
  if (characters.length <= MAX_SUMMARY_CHARS) return text
  let end = MAX_SUMMARY_CHARS
  while (end > 0 && !WHITE_SPACE.test(characters[end] ?? ' ')) end--
  return `${characters.slice(0, end).join('').trimEnd()}…`
}

/** An error's message, when it's a string: one built by hand can hold anything, or a getter that throws. */
function errorMessage(error: Error): string {
  try {
    const message: unknown = error.message
    return typeof message === 'string' ? message : ''
  } catch {
    return ''
  }
}

/** An error's cause, or none when it can't be read: the chain ends there. */
function causeOf(thrown: unknown): unknown {
  try {
    return isError(thrown) ? thrown.cause : undefined
  } catch {
    return undefined
  }
}

/**
 * What a thrown value says: an error's message, a string itself, a number or the like as written, anything else as JSON;
 * nothing for a value that can't be read, such as a revoked proxy or a function whose `toString()` throws, so the
 * messages before it still make the summary.
 */
function messageOf(thrown: unknown): string {
  try {
    if (isError(thrown)) return errorMessage(thrown)
    if (typeof thrown === 'string') return thrown
    if (typeof thrown === 'number' || typeof thrown === 'boolean' || typeof thrown === 'bigint') return `${thrown}`
    // String() rather than toString(): one a function overrides can return anything.
    if (typeof thrown === 'symbol' || typeof thrown === 'function') return String(thrown)
    // Undefined for a value JSON has no text for, such as an object whose `toJSON()` returns nothing; a cyclic object
    // throws.
    const text = JSON.stringify(thrown) as string | undefined
    return text ?? ''
  } catch {
    return ''
  }
}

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
function toolFailure(thrown: unknown): string | undefined {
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
 * A failure's summary: the error's message, then each of its causes' (`cause`), outermost first and joined with `: `,
 * as the Rust SDK joins an error's chain, cut as `bounded` cuts it; the shared words when they say nothing. A child
 * process's failure says only its program and how it ended (`toolFailure`), and ends the chain there.
 */
export function failureSummary(error: unknown): string {
  const parts: string[] = []
  let at: unknown = error
  for (let depth = 0; at !== undefined && at !== null && depth < MAX_FAILURE_CAUSES; depth++) {
    const tool = toolFailure(at)
    if (tool !== undefined) {
      if (!parts.includes(tool)) parts.push(tool)
      break
    }
    const message = messageOf(at).trim()
    if (message && !parts.includes(message)) parts.push(message)
    at = causeOf(at)
  }
  return parts.length ? bounded(parts.join(': ')) : say('extractorFailed')
}
