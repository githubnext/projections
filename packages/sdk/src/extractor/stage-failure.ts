// A pipeline stage's failure (pipeline.ts), which a failure's summary (failure.ts) knows as the SDK's own words: which
// stage failed, never what it says of its cause.

/** The errors a pipeline raised for a stage that failed, each with the words it raised it with. */
const raised = new WeakMap<object, string>()

/** The error a pipeline raises when the stage `name` fails with `cause`. */
export function stageFailure(name: string, cause: unknown): Error {
  const words = `Stage ${JSON.stringify(name)} failed`
  const failure = new Error(words, {cause})
  raised.set(failure, words)
  return failure
}

/**
 * The words a pipeline raised `value` with, for a stage that failed, whatever its `message` says since: undefined for
 * any other value.
 */
export const stageWords = (value: unknown): string | undefined =>
  typeof value === 'object' && value !== null ? raised.get(value) : undefined
