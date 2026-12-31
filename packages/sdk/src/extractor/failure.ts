// A failure's summary (docs/contracts/extractors.md#failures-and-warnings): what an error the extractor didn't report
// with `fail` says where others read it, only in the SDK's words (.decisions/0034-failure-summaries-are-the-sdks-words.md),
// which report.ts writes as the failure report.
import {toolFailure} from './child-process.ts'
import {MAX_FAILURE_CAUSES, MAX_SUMMARY_CHARS} from './constants.ts'
import {isError} from './errors.ts'
import {say} from './messages.ts'
import {shared, type Summaries} from './shared.ts'
import {stageWords} from './stage-failure.ts'
import {causeOf, messageOf, ownWords, toolMessageIn, withoutTool} from './own-words.ts'
import {toolWords} from './tool-error.ts'
import {
  bounded,
  EXTRACTOR_FAILED,
  type FailureMessage,
  type FailureWords,
  PURPOSE_FAILED,
  saidOf,
  sdkMessage,
  withType,
  wordsOf,
} from './words.ts'

/** `summary` led by `purpose`, the author's words for what the extractor was doing, when there is one; bounded. */
function led(purpose: string | undefined, summary: string): string {
  return bounded(ledText(purpose, summary))
}

/** `summary` led by `purpose`, unbounded. */
function ledText(purpose: string | undefined, summary: string): string {
  return purpose === undefined ? summary : `${purpose} failed: ${summary}`
}

/** The words of a summary whose whole text is `text`: none when the summary had to be cut, which they'd no longer say. */
function wordsFitting(text: string, words: FailureWords | undefined): FailureWords | undefined {
  return Array.from(text).length > MAX_SUMMARY_CHARS ? undefined : words
}

/** The error types JavaScript itself defines, which a failure's summary may name. */
const BUILT_IN_ERRORS = [TypeError, RangeError, SyntaxError, ReferenceError, EvalError, URIError, AggregateError] as const

/**
 * The type an error is (`TypeError`), as a failure's summary may say it: the nearest of JavaScript's own error types it
 * inherits from, by identity, else `Error`, never its `name`, which can be anything; nothing for anything else thrown.
 */
function typeOf(thrown: unknown): string | undefined {
  let error: boolean
  try {
    error = isError(thrown)
  } catch {
    return undefined
  }
  if (!error) return undefined
  try {
    return BUILT_IN_ERRORS.find(type => thrown instanceof type)?.name ?? 'Error'
  } catch {
    return 'Error'
  }
}

/**
 * What a failure report's summary shares of an error the extractor didn't report with `fail()`
 * (.decisions/0034-failure-summaries-are-the-sdks-words.md): `'sdk'`, only the SDK's words (the default), or
 * `'messages'`, the error's messages, its causes' outermost first, a failed child process still said only in the SDK's
 * words. Choosing `'messages'` designates your errors' messages for output, shared beyond the run's log (a pull request
 * comment, a CI artifact): you are responsible for none of them holding a tool's output or a secret. Either way the
 * whole error goes to stderr.
 */
export type {Summaries} from './shared.ts'

/** Makes a failure report's summary share what `chosen` says ({@link Summaries}): call it before reading the request. */
export function setSummaries(chosen: Summaries): void {
  // A caller without types can pass anything.
  const known: readonly string[] = ['sdk', 'messages']
  if (!known.includes(chosen)) throw new TypeError(`Summaries are 'sdk' or 'messages', not ${JSON.stringify(chosen)}`)
  // Every copy of the SDK in the process reports with it, whichever reads the request.
  shared.summaries = chosen
}

/** A failure's summary, and its words as the SDKs' messages when it is all in them. */
export interface FailureSaid {
  readonly summary: string
  readonly words?: FailureWords | undefined
}

/** `purpose`, which leads a summary, as the SDKs' message: none without one. */
const purposeSaid = (purpose: string | undefined): readonly FailureMessage[] =>
  purpose === undefined ? [] : [sdkMessage(PURPOSE_FAILED, {purpose})]

/**
 * A failure's summary, in the SDK's words alone: which stages failed (`stageWords`), outermost first, then how a failed
 * child process ended (`toolFailure`), else the error's type. Never a message: one could repeat what a tool was given or
 * wrote, or a secret, and the summary is shared beyond the run's log, which keeps the whole error and which the runner's
 * summary points to. Report a reason you want shared with `fail`.
 */
export function failureSummary(error: unknown, chosen: Summaries = shared.summaries): string {
  return failureSaid(error, chosen).summary
}

/**
 * A failure's summary ({@link failureSummary}) and, in the SDK's own words, those words as messages of the SDKs'
 * catalog, shown in order (decision 0119): none with messages shared, which are the extractor's own.
 */
export function failureSaid(error: unknown, chosen: Summaries = shared.summaries): FailureSaid {
  // What a failed tool wrote, in its whole message, which no other message may share.
  const whole = chosen === 'messages' ? toolMessageIn(error) : ''
  const stages: string[] = []
  const staged: (FailureMessage | undefined)[] = []
  const said: string[] = []
  let type: string | undefined
  let at: unknown = error
  const visited = new Set<unknown>()
  for (let depth = 0; at !== undefined && at !== null && depth < MAX_FAILURE_CAUSES && !visited.has(at); depth++) {
    visited.add(at)
    const tool = toolFailure(at)
    // A failed child process says only how it ended; with messages shared, after the words around it. The purpose its
    // run was given leads either way.
    if (tool !== undefined) {
      const purpose = toolWords(at)?.purpose
      if (chosen === 'messages') return {summary: led(purpose, [...said, tool.words].join(': '))}
      const text = ledText(purpose, [...stages, tool.words].join(': '))
      return {summary: bounded(text), words: wordsFitting(text, wordsOf([...purposeSaid(purpose), ...staged, tool.said]))}
    }
    const stage = stageWords(at)
    const cause = causeOf(at)
    if (stage === undefined) type ??= typeOf(at)
    else if (!stages.includes(stage)) {
      stages.push(stage)
      staged.push(saidOf(at))
    }
    const words = stage ?? withoutTool(ownWords(messageOf(at).trim(), visited.has(cause) ? undefined : cause), whole)
    if (words && !said.includes(words)) said.push(words)
    at = cause
  }
  if (chosen === 'messages') return {summary: said.length ? bounded(said.join(': ')) : say('extractorFailed')}
  const failed = stages.pop() ?? say('extractorFailed')
  const last = stages.length < staged.length ? staged.pop() : sdkMessage(EXTRACTOR_FAILED)
  const text = [...stages, type === undefined ? failed : `${failed} with ${type}`].join(': ')
  return {summary: bounded(text), words: wordsFitting(text, wordsOf([...staged, withType(last, type)]))}
}
