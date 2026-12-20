// The square route primitive's numbers (`orthogonalSpline`, `briefSpline`), re-exported by constants.ts.

// routes/orthogonal.ts

/**
 * The smallest an S's turn shrinks to where its band's tail or its room before the lead-in gives way to a track (see
 * `sTurn`), and the smallest a route's last turn shrinks to where its last leg is shorter than the lead-in asked for
 * (`turnRadii`), in drawing units: still a turn, meeting the route's start or its lead-in.
 */
export const smallestTurn = 4

// routes/brief.ts

/**
 * The most of a brief S's sideways shift its straight slant covers, as a share of the shift (see `briefShape`): the
 * slant covers this share less the shift's share of two full turns, so it shortens to nothing both for a tiny shift
 * and as the shift nears two full turns, where the S becomes two quarter turns.
 */
export const briefSlantShare = 0.5
/** How many halvings find the largest bend radius a brief S fits its room with (`briefFitting`): well under a hundredth. */
export const briefFitSteps = 24
/**
 * How far a cubic's handles reach along its tangents, as a share of its radius, to draw a circular arc of `angle`
 * radians: (4/3) · tan(angle / 4), the standard approximation.
 */
export const arcHandle = (angle: number) => (4 / 3) * Math.tan(angle / 4)
