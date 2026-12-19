// A pipeline stage's failure (pipeline.ts), which a failure's summary (failure.ts) knows as the SDK's own words: which
// stage failed, never what it says of its cause.

/** The errors a pipeline raised for a stage that failed. */
const raised = new WeakSet<object>()

/** The error a pipeline raises when the stage `name` fails with `cause`. */
export function stageFailure(name: string, cause: unknown): Error {
  const failure = new Error(`Stage ${JSON.stringify(name)} failed`, {cause})
  raised.add(failure)
  return failure
}

/** Whether `value` is an error a pipeline raised for a stage that failed. */
export const isStageFailure = (value: unknown): boolean => typeof value === 'object' && value !== null && raised.has(value)
