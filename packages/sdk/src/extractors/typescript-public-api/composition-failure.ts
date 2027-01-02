// What's wrong with a composition, kept apart from the analysis failures the project's tolerated errors explain.

/**
 * What's wrong with the composition, or a guarantee a stage broke, in the SDK contract's words: the extraction's failure
 * as it is, never an analysis failure, though the project has tolerated errors.
 */
export class CompositionFailure extends Error {
  constructor(error: unknown) {
    super(error instanceof Error ? error.message : String(error), {cause: error})
    this.name = 'CompositionFailure'
  }
}

/** `act`, whose failure is a {@link CompositionFailure}. */
export function composing(act: () => void): void {
  try {
    act()
  } catch (error) {
    throw new CompositionFailure(error)
  }
}
