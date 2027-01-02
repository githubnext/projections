// A pipeline stage's failure (pipeline.ts), which a failure's summary (failure.ts) knows as the SDK's own words: which
// stage failed, never what it says of its cause. They're kept in one registry for the process, under a registered
// symbol, so a copy of this module (an installed library's beside the CLI's embedded one) knows them too, whatever the
// error's message says since; an error can't carry words of its own into it.
import {recordSaid, sdkMessage} from './words.ts'

/** The registry's key on `globalThis`. */
const REGISTRY = Symbol.for('githubnext.projections.extractor.stageFailures')

/** The errors pipelines raised for stages that failed, each with the words it raised it with. */
interface Registry {
  readonly get: (failure: object) => string | undefined
  readonly set: (failure: object, words: string) => void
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
  const raised = new WeakMap<object, string>()
  const made: Registry = Object.freeze({
    get: (failure: object) => raised.get(failure),
    set: (failure: object, words: string) => void raised.set(failure, words),
  })
  Object.defineProperty(globalThis, REGISTRY, {value: made, enumerable: false, writable: false, configurable: false})
  return made
}

const raised = registry()

/** The error a pipeline raises when the stage `name` fails with `cause`. */
export function stageFailure(name: string, cause: unknown): Error {
  const stage = JSON.stringify(name)
  const words = `Stage ${stage} failed`
  const failure = new Error(words, {cause})
  raised.set(failure, words)
  // The name as written, quoted as the words quote it.
  recordSaid(failure, sdkMessage('sdk.stage-failed', {stage}))
  return failure
}

/**
 * The words a pipeline raised `value` with, for a stage that failed, whatever its `message` says since: undefined for
 * any other value.
 */
export function stageWords(value: unknown): string | undefined {
  if (typeof value !== 'object' || value === null) return undefined
  const words: unknown = raised.get(value)
  return typeof words === 'string' ? words : undefined
}
