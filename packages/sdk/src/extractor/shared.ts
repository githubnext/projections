// What every copy of the SDK in one process shares (the CLI's embedded one and an installed library's): which document
// holds stdout, which takes one, and what a failure's summary shares (.decisions/0034-failure-summaries-are-the-sdks-words.md).

/** Where every copy of the SDK finds the process's shared state. */
const SHARED = Symbol.for('githubnext.projections.extractor.shared')

/** What a failure report's summary shares: only the SDK's words, or the error's messages too. */
export type Summaries = 'sdk' | 'messages'

/** The process's shared state. */
export interface Shared {
  /** The document stdout holds, once it holds one. */
  stdout: 'extraction' | 'failure' | undefined
  summaries: Summaries
}

/** Whether `value` is the shared state, as another copy of the SDK made it. */
const isShared = (value: unknown): value is Shared =>
  typeof value === 'object' &&
  value !== null &&
  'stdout' in value &&
  'summaries' in value &&
  (value.summaries === 'sdk' || value.summaries === 'messages')

/** The process's shared state: another copy's, or a new one. */
function sharedState(): Shared {
  const found: unknown = Reflect.get(globalThis, SHARED)
  if (isShared(found)) return found
  const made: Shared = {stdout: undefined, summaries: 'sdk'}
  Object.defineProperty(globalThis, SHARED, {value: made, enumerable: false, writable: false, configurable: false})
  return made
}

export const shared = sharedState()
