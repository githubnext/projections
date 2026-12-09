/**
 * The limits `routeCraft` measures against, in the route's own drawing units (CSS px at a zoom of 1). They sit a
 * little inside the kit's own (`arrowHeadLeadIn`, `boundaryGutter`, `boundaryPadding`), so a route the kit draws
 * passes with room to spare.
 */
export const routeCraftLimits = {
  /** Shortest straight run of shaft behind an arrowhead's base: no bend directly behind the head. */
  approach: 8,
  /** Least distance behind an arrowhead's base that a route may cross a boundary's outline: room for the head inside it. */
  headRoom: 8,
  /** How near a boundary's outline a route's run counts as running along it. */
  gutter: 8,
  /** How long a run within `gutter` of an outline, and along it, may be: a crossing is never this long. */
  along: 12,
  /** How near a boundary's corner a route may cross its outline. */
  corner: 12,
  /** How far inside a boundary a route must run, and for how long, to count as passing through it. */
  inside: 4,
}

/** How far a route's points may stray from the line it ends on, in drawing units, and still count as running straight. */
export const straightTolerance = 0.35
/** Leeway on `routeCraftLimits.approach`, for the rounding of a measured path's length. */
export const approachLeeway = 0.25
/** A reported approach length is rounded to this fraction of a unit. */
export const approachPrecision = 10
/** Shortest route, in screen pixels, that is measured at all: shorter is a dot, not a route. */
export const shortestRoute = 4
/** How opaque a route or boundary must be drawn to be measured: one fading in or out is passed by. */
export const shownOpacity = 0.5
/** How steep a step may be, as the ratio of its rise to its length, and still run along a side of an outline. */
export const alongSlope = 0.4
/**
 * The spacing of a route's samples, in drawing units: the route's length over `sampleCount` (so a long route costs a
 * bounded number), kept between `finestSample` and `coarsestSample` (fine enough to see a bend behind the head).
 */
export const finestSample = 1
/** See `finestSample`. */
export const coarsestSample = 4
/** See `finestSample`. */
export const sampleCount = 500
/** How far a route may turn from the line it ends on, in radians, and still count as running straight into its head. */
export const straightAngle = 0.02
/** The step back along a route over which its heading is measured, in drawing units (see `straightAngle`). */
export const straightStep = 0.5
/** How closely the end of a straight run is found, in drawing units. */
export const straightPrecision = 0.05
/** How closely where a route crosses an outline is found, in drawing units along the route. */
export const crossingPrecision = 0.05
