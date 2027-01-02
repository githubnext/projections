// Where a relationship's line is drawn among the cards (`graph-canvas/link-depth.ts`).

/** Points read along each segment of a line, to find where it comes out from under the cards covering its lower end. */
export const linkDepthSamples = 8
/** Layout units the mask of a tucked line reaches each way from the drawing's origin: past any drawing. */
export const tuckMaskReach = 1e6
