// A pipeline stage's failure (pipeline.ts), which a failure's summary (failure.ts) knows as the SDK's own words: which
// stage failed, never what it says of its cause. They're kept under a registered symbol, read-only, so a copy of this
// module (an installed library's beside the CLI's embedded one) knows them too, whatever the error's message says since.

/** The key of the words a pipeline raised a stage's failure with. */
const STAGE_WORDS = Symbol.for('githubnext.projections.extractor.stageWords')

/** The error a pipeline raises when the stage `name` fails with `cause`. */
export function stageFailure(name: string, cause: unknown): Error {
  const words = `Stage ${JSON.stringify(name)} failed`
  const failure = new Error(words, {cause})
  Object.defineProperty(failure, STAGE_WORDS, {value: words, enumerable: false, writable: false, configurable: false})
  return failure
}

/**
 * The words a pipeline raised `value` with, for a stage that failed, whatever its `message` says since: undefined for
 * any other value, or one that can't be read.
 */
export function stageWords(value: unknown): string | undefined {
  try {
    if (typeof value !== 'object' || value === null) return undefined
    const kept = Object.getOwnPropertyDescriptor(value, STAGE_WORDS)
    return kept && !kept.writable && !kept.configurable && typeof kept.value === 'string' ? kept.value : undefined
  } catch {
    return undefined
  }
}
