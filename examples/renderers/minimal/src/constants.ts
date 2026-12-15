// The minimal renderer's numbers, named once.

/** Step i of n is reached halfway through its slot, at (i + stepReachedShare) / n. */
export const stepReachedShare = 0.5
/** A progress within this of a step's reaching point counts as reaching it: float rounding, not a real difference. */
export const progressEpsilon = 1e-9
