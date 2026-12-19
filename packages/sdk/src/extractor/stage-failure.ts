// A pipeline stage's failure (pipeline.ts), which a failure's summary (failure.ts) knows as the SDK's own words: which
// stage failed, never what it says of its cause. They're kept in one registry for the process, under a registered
// symbol, so a copy of this module (an installed library's beside the CLI's embedded one) knows them too, whatever the
// error's message says since; an error can't carry words of its own into it.

/** The registry's key on `globalThis`. */
const REGISTRY = Symbol.for('githubnext.projections.extractor.stageFailures')

/** The errors pipelines raised for stages that failed, each with the words it raised it with. */
const raised: WeakMap<object, string> = ((globalThis as Record<symbol, unknown>)[REGISTRY] ??= new WeakMap<object, string>()) as WeakMap<
  object,
  string
>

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
