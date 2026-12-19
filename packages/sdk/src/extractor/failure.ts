// A failure's summary (docs/contracts/extractors.md#failures-and-warnings): what an error the extractor didn't catch
// says, its causes' messages joined as the other SDKs join them, which report.ts writes as the failure report.
import {heldTool, toolFailure} from './child-process.ts'
import {MAX_FAILURE_CAUSES, MAX_SUMMARY_CHARS, WHITE_SPACE} from './constants.ts'
import {errorMessage, isError} from './errors.ts'
import {say} from './messages.ts'
import {stageWords} from './stage-failure.ts'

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

/** `message` without its cause's message when it repeats it, alone or after `: `: the chain says it next. */
function ownWords(message: string, cause: unknown): string {
  const said = cause === undefined || cause === null ? '' : messageOf(cause).trim()
  if (!said) return message
  if (message === said) return ''
  return message.endsWith(`: ${said}`) ? message.slice(0, -`: ${said}`.length).trimEnd() : message
}

/**
 * A failure's summary: the error's message, then each of its causes' (`cause`), outermost first and joined with `: `,
 * as the Rust SDK joins an error's chain, cut as `bounded` cuts it; the shared words when they say nothing. A message
 * that repeats its cause's after `: ` says only its own words. An error that holds a failed child process, or may
 * (`heldTool`), says only the SDK's own words, since any other message could repeat what the process was given or
 * wrote: which stage failed (`stageWords`), then the process's program and how it ended (`toolFailure`).
 */
export function failureSummary(error: unknown): string {
  const held = heldTool(error)
  const guarded = held.tool !== undefined || !held.complete
  const parts: string[] = []
  const add = (part: string) => {
    if (part && !parts.includes(part)) parts.push(part)
  }
  let at: unknown = error
  let named = false
  const visited = new Set<unknown>()
  for (let depth = 0; at !== undefined && at !== null && depth < MAX_FAILURE_CAUSES; depth++) {
    visited.add(at)
    const tool = toolFailure(at)
    if (tool !== undefined) {
      add(tool)
      named = true
      break
    }
    const cause = causeOf(at)
    // A cause the chain won't reach (one it has been through, or past its depth) can't say what it repeats.
    const next = visited.has(cause) || depth + 1 >= MAX_FAILURE_CAUSES ? undefined : cause
    if (!guarded) add(ownWords(messageOf(at).trim(), next))
    else add(stageWords(at) ?? '')
    at = next
  }
  if (!named && held.tool !== undefined) add(toolFailure(held.tool) ?? '')
  return parts.length ? bounded(parts.join(': ')) : say('extractorFailed')
}
