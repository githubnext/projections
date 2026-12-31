// A tool the SDK's runner ran (tool-runner.ts) that couldn't run to a usable result, and what a failure's summary
// (failure.ts) says of it: which tool and how, in the SDK's own words, never what it was given or wrote
// (.decisions/0034-failure-summaries-are-the-sdks-words.md), led by the purpose the extractor gave the run. The words
// are kept in one registry for the process, under a registered symbol, as a stage's failure's are (stage-failure.ts):
// a copy of this module knows them too, and an error can't carry words of its own into it.
import {constants} from 'node:os'
import {KIBIBYTE, MEBIBYTE, TENTHS} from './constants.ts'
import {MAX_STDOUT} from './constants/contract.generated.ts'
import {type FailureMessage, recordSaid, sdkMessage, stoppedArgs} from './words.ts'

/** The registry's key on `globalThis`. */
const REGISTRY = Symbol.for('githubnext.projections.extractor.toolFailures')

/** What a summary says of a failed run: the SDK's words for which tool and how, and the run's purpose. */
export interface ToolWords {
  readonly words: string
  readonly purpose: string | undefined
}

/** The errors the runner raised, each with what a summary says of it. */
interface Registry {
  readonly get: (failure: object) => ToolWords | undefined
  readonly set: (failure: object, words: ToolWords) => void
}

/** Whether `value` is a registry, as another copy of this module made it. */
const isRegistry = (value: unknown): value is Registry =>
  typeof value === 'object' &&
  value !== null &&
  'get' in value &&
  typeof value.get === 'function' &&
  'set' in value &&
  typeof value.set === 'function'

/** The process's registry: another copy of this module's, or a new one. */
function registry(): Registry {
  const found: unknown = Reflect.get(globalThis, REGISTRY)
  if (isRegistry(found)) return found
  const raised = new WeakMap<object, ToolWords>()
  const made: Registry = Object.freeze({
    get: (failure: object) => raised.get(failure),
    set: (failure: object, words: ToolWords) => void raised.set(failure, words),
  })
  Object.defineProperty(globalThis, REGISTRY, {value: made, enumerable: false, writable: false, configurable: false})
  return made
}

const raised = registry()

/** What a summary says of `thrown` when the SDK's runner raised it; undefined for anything else. */
export function toolWords(thrown: unknown): ToolWords | undefined {
  return typeof thrown === 'object' && thrown !== null ? raised.get(thrown) : undefined
}

/** `purpose` on one line, its whitespace runs made single spaces; undefined when nothing is left. */
export function oneLine(purpose: string | undefined): string | undefined {
  const words = (purpose ?? '').split(/\s+/u).filter(Boolean)
  return words.length > 0 ? words.join(' ') : undefined
}

/** `bytes` for people: `64 MiB`, `1.5 MiB`, `812 KiB`, `96 bytes`. */
export function sizeText(bytes: number): string {
  if (bytes >= MEBIBYTE && bytes % MEBIBYTE === 0) return `${bytes / MEBIBYTE} MiB`
  if (bytes >= MEBIBYTE) {
    // In whole tenths, a half rounded up, as the SDKs' catalog's `:kit:bytes` rounds it: never a float's approximation.
    const tenths = Math.floor(bytes / MEBIBYTE) * TENTHS + Math.floor(((bytes % MEBIBYTE) * TENTHS + MEBIBYTE / 2) / MEBIBYTE)
    return `${Math.floor(tenths / TENTHS)}.${tenths % TENTHS} MiB`
  }
  if (bytes >= KIBIBYTE) return `${Math.floor(bytes / KIBIBYTE)} KiB`
  return `${bytes} bytes`
}

/**
 * A tool that couldn't run to a usable result: it didn't start ({@link ToolNotStartedError}), failed
 * ({@link ToolFailedError}), wrote more than the extraction may read ({@link ToolOutputTooLargeError}), or wrote stdout
 * that isn't UTF-8. A failure's summary says only which tool and how, led by its {@link ToolError.purpose}.
 */
export class ToolError extends Error {
  /** The tool, as the command named it. */
  readonly tool: string
  /** What the extractor was doing when it failed, as the run's `purpose` said it, on one line; undefined without one. */
  readonly purpose: string | undefined

  /**
   * The tool `tool`, which couldn't run, saying so in `message`; a summary says `words` of it, which `options.said` is
   * as a message of the SDKs' catalog.
   */
  constructor(
    message: string,
    tool: string,
    words: string,
    options: {purpose?: string | undefined; cause?: unknown; said?: FailureMessage | undefined} = {},
  ) {
    super(message, options.cause === undefined ? undefined : {cause: options.cause})
    this.name = new.target.name
    this.tool = tool
    this.purpose = oneLine(options.purpose)
    raised.set(this, {words, purpose: this.purpose})
    if (options.said !== undefined) recordSaid(this, options.said)
  }
}

/** A tool that didn't start: it doesn't exist, isn't executable, or its working directory is missing. */
export class ToolNotStartedError extends ToolError {
  /** The tool `tool`, which didn't start because of `options.cause`. */
  constructor(tool: string, options: {purpose?: string | undefined; cause?: unknown} = {}) {
    super(`Could not start ${tool}`, tool, `Could not start ${tool}`, {...options, said: sdkMessage('sdk.tool-not-started', {tool})})
  }
}

/** How a tool that ran and failed ended, and what it wrote. */
export interface ToolEnding {
  /** Its exit code, or null when a signal stopped it. */
  readonly exitCode: number | null
  /** The signal that stopped it, or null. */
  readonly signal: NodeJS.Signals | null
  /** What it wrote to stdout, up to the limit it was held to, as UTF-8 (invalid bytes replaced). */
  readonly stdout: string
  /** The end of what it wrote to stderr, as {@link ToolOutput.stderr} keeps it. */
  readonly stderr: string
  /** What it said about its failure: the end of its stderr or, when that's blank, of its stdout. */
  readonly said: string
}

/** `signal`'s name when Node knows it (`SIGKILL`). */
export const signalName = (signal: unknown): string | undefined =>
  typeof signal === 'string' && Object.hasOwn(constants.signals, signal) ? signal : undefined

/**
 * What stopped a process, said after `was stopped by`: `signal`'s name when Node knows it (`SIGKILL`), else `a signal`,
 * as for one Node can't name (SIGEMT on macOS, a real-time signal on Linux), which it gives as `''`, with no number.
 */
export const stoppedBy = (signal: unknown): string => signalName(signal) ?? 'a signal'

/** How `ending` ended, in the SDK's words, after `tool`. */
const endedWords = (tool: string, ending: ToolEnding): string =>
  ending.exitCode === null ? `${tool} was stopped by ${stoppedBy(ending.signal)}` : `${tool} exited with exit code ${ending.exitCode}`

/** How `ending` ended, as the SDKs' message ({@link endedWords}). */
const endedMessage = (tool: string, ending: ToolEnding): FailureMessage =>
  ending.exitCode === null
    ? sdkMessage('sdk.tool-stopped', {tool, ...stoppedArgs(signalName(ending.signal))})
    : sdkMessage('sdk.tool-exited', {tool, code: ending.exitCode})

/** A tool that ran and failed (exited with a status other than 0, or a signal stopped it); its message ends with what it said. */
export class ToolFailedError extends ToolError {
  /** Its exit code, or null when a signal stopped it. */
  readonly exitCode: number | null
  /** The signal that stopped it, or null. */
  readonly signal: NodeJS.Signals | null
  /** What it wrote to stdout, up to the limit it was held to, as UTF-8 (invalid bytes replaced). */
  readonly stdout: string
  /** The end of what it wrote to stderr. */
  readonly stderr: string
  /** What it said about its failure: the end of its stderr or, when that's blank, of its stdout. */
  readonly said: string

  /** The tool `tool`, which ended as `ending` says. */
  constructor(tool: string, ending: ToolEnding, options: {purpose?: string | undefined} = {}) {
    const words = endedWords(tool, ending)
    super(ending.said ? `${words}: ${ending.said}` : words, tool, words, {...options, said: endedMessage(tool, ending)})
    this.exitCode = ending.exitCode
    this.signal = ending.signal
    this.stdout = ending.stdout
    this.stderr = ending.stderr
    this.said = ending.said
  }
}

/**
 * What `tool` writing `written` bytes (undefined: more than `MAX_STDOUT`) past `limit` says: the run's own `maxStdout`
 * when that was `limit`, below the extraction's (`extractionLimit`), else the definition's `execution.maxOutputBytes`.
 */
function overWords(tool: string, limit: number, written: number | undefined, extractionLimit: number | undefined): string {
  const max = sizeText(MAX_STDOUT)
  if (written !== undefined && extractionLimit !== undefined) {
    const over = `${tool} wrote ${written} bytes (${sizeText(written)}) to stdout, more than the command's limit of ${limit} bytes (${sizeText(limit)}), which its maxStdout sets`
    if (written <= extractionLimit) {
      return `${over}: set maxStdout to at least ${written} (it may be up to the extraction's limit of ${extractionLimit} bytes, ${sizeText(extractionLimit)})`
    }
    return `${over}: set maxStdout and execution.maxOutputBytes to at least ${written} (execution.maxOutputBytes may be up to ${MAX_STDOUT}, ${max})`
  }
  if (written === undefined) {
    return `${tool} wrote more than ${MAX_STDOUT} bytes (${max}) to stdout, the most execution.maxOutputBytes may allow: narrow what the projection extracts (its inputs or execution.scope) or split it into several`
  }
  return `${tool} wrote ${written} bytes (${sizeText(written)}) to stdout, more than the extraction's limit of ${limit} bytes (${sizeText(limit)}), which execution.maxOutputBytes sets: set execution.maxOutputBytes to at least ${written} (it may be up to ${MAX_STDOUT}, ${max})`
}

/** The setting of a run that bounds its stdout below the extraction's limit, as this SDK names it. */
const SETTING = 'maxStdout'

/** What {@link overWords} says, as the SDKs' message: which limit `tool` wrote past (`over`), and which setting raises it. */
function overMessage(tool: string, limit: number, written: number | undefined, extractionLimit: number | undefined): FailureMessage {
  const args = {tool, setting: SETTING, most: MAX_STDOUT}
  if (written === undefined) return sdkMessage('sdk.tool-output-too-large', {...args, over: 'most'})
  const sizes = {written, limit}
  if (extractionLimit === undefined) return sdkMessage('sdk.tool-output-too-large', {...args, ...sizes, over: 'extraction'})
  const over = written <= extractionLimit ? 'command' : 'command-and-extraction'
  return sdkMessage('sdk.tool-output-too-large', {...args, ...sizes, extraction: extractionLimit, over})
}

/**
 * A tool that wrote more to stdout than the extraction may read, or than its run allowed (`maxStdout`): not a missing
 * or broken tool, so its message says which setting (the run's `maxStdout` or the definition's
 * `execution.maxOutputBytes`) raises the limit, or that none can.
 */
export class ToolOutputTooLargeError extends ToolError {
  /** The limit it was held to, in bytes. */
  readonly limit: number
  /** How much it wrote, in bytes, or undefined when that was more than `MAX_STDOUT`. */
  readonly written: number | undefined
  /** The extraction's limit when the run's own, lower `maxStdout` was `limit`; undefined when `limit` is the extraction's. */
  readonly extractionLimit: number | undefined

  /** The tool `tool`, which wrote `written` bytes (undefined: more than `MAX_STDOUT`) past `limit`. */
  constructor(
    tool: string,
    limit: number,
    written: number | undefined,
    options: {purpose?: string | undefined; extractionLimit?: number | undefined} = {},
  ) {
    const words = overWords(tool, limit, written, options.extractionLimit)
    super(words, tool, words, {...options, said: overMessage(tool, limit, written, options.extractionLimit)})
    this.limit = limit
    this.written = written
    this.extractionLimit = options.extractionLimit
  }
}
