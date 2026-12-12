// The example renderer's numbers, named once: a renderer keeps its sizes, thresholds and timings in a constants file.

/**
 * Where in its slot a step counts as reached: halfway, so the holds a host may make at each slot's end always show a
 * settled frame.
 */
export const REACHED_IN_SLOT = 0.5
/** Float slack when comparing progress with a step's reach, so a step at exactly its reach is reached. */
export const PROGRESS_EPSILON = 1e-9
