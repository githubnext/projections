// What the checks measure of the stage's frame: how content sits against its edges, what frames it, and what the host
// reveals and overlays at its top and foot.

/**
 * How evenly the cards, panels and tables on the stage sit in the frame (probe call `stageInsets`): how many outermost
 * ones there are, the first, and the space between their union and the frame's top, sides and the content's end, CSS
 * px, and the host's `stage-inset-top` when it sends one. `fitted` names the zoomable canvas or filling root of a renderer that centres a fitted drawing instead.
 */
export interface StageInsetsMeasurement {
  cards: number
  first?: string
  /** The host's `stage-inset-top`, CSS px: the top the host overlays, which the top inset must at least clear. */
  overlaid?: number
  insets?: {top: number; right: number; bottom: number; left: number}
  fitted?: string
}

/** A kit card's insets (probe call `cardInsets`): its content's distance from its top and bottom edges, CSS px. */
export interface CardInsets {
  card: string
  top: number
  bottom: number
}

/**
 * What frames the stage (probe call `stageFrame`): elements whose edge runs along both of the frame's sides, inside its
 * stage padding, and elements other than the document that scroll vertically, each described.
 */
export interface StageFrameMeasurement {
  framing: string[]
  scrollers: string[]
}

/** The unit `stage-frame` selects (probe call `revealTarget`): its ID, and whether it is taller than the frame shows. */
export interface RevealTarget {
  id: string
  tall: boolean
}

/**
 * Where a revealed item lies in the frame (probe call `revealed`), the top the stage pads, and the line at the frame's
 * foot it must end above, CSS px.
 */
export interface RevealedItem {
  /** Its first element's top, or `null` when nothing draws it. */
  top: number | null
  /** Its element's bottom, or `null` when nothing draws it. */
  bottom?: number | null
  allowance: number
  /** The frame's height less the host's `stage-inset-bottom`: what the host overlays lies below it. */
  foot?: number
}

/**
 * What a renderer draws against the stage's foot (probe call `footClear`), where a host overlays its floating legend
 * and summary (`stage-inset-bottom`), CSS px from the frame's top.
 */
export interface FootClearMeasurement {
  /** The host's `stage-inset-bottom`, 0 when it sends none. */
  inset: number
  /** The frame's height less `inset`: what the host overlays lies below it, so content must end at or above it. */
  line: number
  /** The zoomable canvas (`data-zoom`) or filling kit root (`data-fill`) of a renderer that centres a fitted drawing. */
  fitted?: string
  /** The zoomable canvas's zoom multiple (its `data-zoom`, 1 fitted), when it has one. */
  zoom?: number
  /** Whether the zoomable canvas scrolls vertically: drawn taller than it, as zoomed in or opened at the text floor. */
  scrolls?: boolean
  /** The lowest content drawn (an entity, a card, a marked content region or a line of text), where visible. */
  lowest?: {element: string; bottom: number}
}

/** The unit `foot-clear` selects (probe call `footTarget`): one that fits the stage but ends under its foot, by ID. */
export interface FootTarget {
  id: string
  /** Its bottom, CSS px from the frame's top, before it is revealed. */
  bottom: number
}
