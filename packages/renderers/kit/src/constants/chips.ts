// A chip's geometry: a small filled shape on a card (a request method's pill, a band's glyph disc), drawn with
// surface-chips.css's fill and hairline.

/** A chip's hairline, in card units: drawn inside its box, over its fill, as an HTML pill's border is, so the box keeps its size. */
export const chipEdge = 1
/**
 * The clear ring, in card units, around a glyph disc that a disc stacked behind it leaves: the one behind is cut away
 * under it, so two translucent chips never overlap into a darker crescent.
 */
export const discStackGap = 1
