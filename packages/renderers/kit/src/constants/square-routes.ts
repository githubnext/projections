// How square routes are read back, carried and drawn while they move (`routes/square.ts`, `routes/course.ts`,
// `routes/square-waves.ts`).

/**
 * How far a heading may lean off the page's axes, as the other component of its unit vector, and still head square
 * across or along: what path data rounded to hundredths leaves of a straight run's handles, with room to spare.
 */
export const squareSlope = 0.01
/** The fewest runs a carried course has with a run beside each end free to move: two end runs and one between. */
export const freeEndRuns = 3
/**
 * How a route is matched against a drawing of its course (`draws`), in the drawing's samples: how far back and ahead of
 * where the last point was found each point is looked for, and how many times `cornerFidelity` away a point may lie
 * before the drawing is plainly another course.
 */
export const drawsWindow = {back: 2, ahead: 8, far: 10} as const
/**
 * How close to a quarter turn, in radians, a narrow jog's gentle wave may turn and still be drawn as one in a moving
 * route's frame (`squareSpline`): closer, it is drawn as the two quarter turns it all but is, so no bend reads as half
 * a quarter turn and half not. About 3°.
 */
export const waveQuarterMargin = Math.PI / 60
/**
 * The narrowest jog, in layout units, a moving route's frame draws as a gentle wave (`squareSpline`): narrower (a run
 * whose ends drift a fraction of a unit apart mid-move), its two small turns differ from a wave by less than half of it,
 * while a wave that shallow reaches along for several units and reads as a slant.
 */
export const waveLeastShift = 1
