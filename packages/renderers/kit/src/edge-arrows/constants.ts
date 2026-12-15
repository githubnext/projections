// The sizes, costs and limits `boxEdge` routes by among cards and the boundaries round them, in drawing units.

/** How far routes keep off a boundary's outline, except where they cross it, and off its heading. */
export const boundaryGutter = 12
/** How far a boundary's heading sits in from its outline's left and top (`boundaryAround`). */
export const boundaryHeadingInset = 16
/** How steep a stretch may be, as the ratio of its rise to its length, and still run along an outline's side. */
export const alongSlope = 0.4
/** What crossing an outline costs a course on the grid, so it crosses one only to enter or leave its boundary. */
export const outlineCrossingCost = 40
/** What running near an outline costs a course, a unit, so with room it takes the middle of a gap. */
export const outlineBesideCost = 0.25
/** How near an outline, in gutters (`boundaryGutter`), a course's run counts as near it for `outlineBesideCost`. */
export const outlineNearGutters = 3
/** The straight stub a course on the grid leaves its source by before it may turn. */
export const departureStub = 14
/** What a turn costs a course on the grid, against its length: fewer turns over a slightly shorter way. */
export const turnCost = 28
/** The corner radius of a course drawn orthogonal, or beside a boundary's outline, so a corner never cuts its gutter. */
export const tightCornerRadius = 8
/** The corner radius of a course drawn curved, where no outline is near. */
export const roundCornerRadius = 36
/**
 * An arrow's curve between two cards, and a blocked arrow's candidate curves (`leastOverlap`): their handles reach this
 * share of the distance between their ends, between `candidateReachMin` and `candidateReachMax`.
 */
export const candidateReachShare = 0.35
/** See `candidateReachShare`. */
export const candidateReachMin = 18
/** See `candidateReachShare`. */
export const candidateReachMax = 64
/** The shortest handle a curve finished into an arrowhead's lead-in arrives by (`finishArrow`). */
export const minimumHandle = 8
/**
 * How far a run may go along an outline, within `boundaryGutter` of it, before a route counts as running along it: a
 * crossing is never this long, and it stays inside the renderer check's limit (`link-craft`, 12 units within 8 of an
 * outline) by one sample (`respectsBoundaries` samples every 4 units).
 */
export const alongLimit = 8
/**
 * How far a run may sit off its gap's centre line, or off square to it, and still count as on it (`gapLegCost`): the
 * rounding of a route's arithmetic, not a looseness in the rule.
 */
export const gapTolerance = 0.01
/** The closest `gapLanes` packs routes that share a gap beside a port-fixed shaft, before it stops keeping clear of it. */
export const minimumLaneSpacing = 2
/** How far apart a route is sampled to check it against cards and boundaries (`respectsBoundaries`). */
export const boundarySampleSpacing = 4
/**
 * A target more than this below its source's bottom, and off to a side, is reached by an arrow that leaves the source's
 * bottom and enters the target's top, its ports `downwardSpread` of the cards' offset toward each other and at least
 * `downwardPortInset` in from their corners.
 */
export const downwardDrop = 40
/** See `downwardDrop`. */
export const downwardSpread = 0.22
/** See `downwardDrop`. */
export const downwardPortInset = 20
/** A rounded corner's cubic handles are this share of its radius: a quarter circle's, 4/3 · tan(π/8). */
export const cornerHandle = 0.55228475
/** A course flows through its inner legs, so it needs at least this many corners, its ends included, to have one. */
export const flowingCorners = 4
/** The most inner legs a flowing curve passes through, the longest first. */
export const flowingLanes = 4
/**
 * A flowing curve's handles: at its ends, `endShare` of the way to the next waypoint and at most `endMost`; at a lane's
 * middle, at most `innerMost`, half the lane and `innerBeyondHalf` more, and `innerShare` of the way to either neighbour.
 */
export const flowingHandle = {endShare: 0.45, endMost: 64, innerMost: 90, innerBeyondHalf: 12, innerShare: 0.7} as const
/** How far apart a flowing curve is sampled to check it against cards. */
export const flowingSampleSpacing = 4
