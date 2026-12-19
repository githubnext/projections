// A failure's summary (docs/contracts/extractors.md#failures-and-warnings): what an error the extractor didn't report
// with `fail` says where others read it, only in the SDK's words (.decisions/0034-failure-summaries-are-the-sdks-words.md),
// which report.ts writes as the failure report.
import {toolFailure} from './child-process.ts'
import {MAX_FAILURE_CAUSES, MAX_SUMMARY_CHARS, TYPE_NAME, WHITE_SPACE} from './constants.ts'
import {isError} from './errors.ts'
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

/** The type an error says it is (`TypeError`), when its name is one, else `Error`; nothing for anything else thrown. */
function typeOf(thrown: unknown): string | undefined {
  try {
    if (!isError(thrown)) return undefined
    const name: unknown = Reflect.get(thrown, 'name')
    return typeof name === 'string' && TYPE_NAME.test(name) ? name : 'Error'
  } catch {
    return undefined
  }
}

/**
 * A failure's summary, in the SDK's words alone: which stages failed (`stageWords`), outermost first, then how a failed
 * child process ended (`toolFailure`), else the error's type. Never a message: one could repeat what a tool was given or
 * wrote, or a secret, and the summary is shared beyond the run's log, which keeps the whole error and which the runner's
 * summary points to. Report a reason you want shared with `fail`.
 */
export function failureSummary(error: unknown): string {
  const stages: string[] = []
  let type: string | undefined
  let at: unknown = error
  const visited = new Set<unknown>()
  for (let depth = 0; at !== undefined && at !== null && depth < MAX_FAILURE_CAUSES && !visited.has(at); depth++) {
    visited.add(at)
    const tool = toolFailure(at)
    if (tool !== undefined) return bounded([...stages, tool].join(': '))
    const stage = stageWords(at)
    if (stage === undefined) type ??= typeOf(at)
    else if (!stages.includes(stage)) stages.push(stage)
    at = causeOf(at)
  }
  const failed = stages.pop() ?? say('extractorFailed')
  return bounded([...stages, type === undefined ? failed : `${failed} with ${type}`].join(': '))
}
