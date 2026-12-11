// The testing package's sizes, thresholds and tolerances, named once and grouped by the module that uses them.

/**
 * The frames `stage-overflow` measures, CSS px: a desktop window (Playwright's Desktop Chrome) and the renderer gallery's
 * stage beside its list of examples and its notes at a 1440px window.
 */
export const stageOverflowWidths: readonly number[] = [1280, 748]
/** How many characters of a value a report shows before the separator it is about (`…References|,`). */
export const separatorContext = 12
/** CSS px a box's content may run past its width, from rounding, before the box counts as cutting it short. */
export const overflowSlack = 0.5

/** Milliseconds in a second, for saying a wait in seconds. */
export const MS_PER_SECOND = 1000

// measure/text-cuts.ts

/**
 * The wrap-before-truncating rule's line limit for a title, as the kit's `titleLines` states it: text cut short on
 * fewer lines than this, where it could break onto more, is reported by `wrap-before-cut`.
 */
export const titleLines = 3
/**
 * The fewest lines a changed value's old and new sides, together, take before a cut of either is allowed: a diff card
 * wraps a change whole onto up to twice this (the kit's `changedValueLines`), and a change cut on fewer had room to
 * grow. Twice `titleLines`, a title's limit for each side.
 */
export const changeCutLines = 2 * titleLines
/** Most cut texts `textCuts` reports in one view: enough to show the pattern, few enough to read. */
export const cutTextReported = 20

// measure/covered.ts

/** Most covered texts `coveredText` reports: enough to show the pattern, few enough to read. */
export const coveredReported = 10
/** How much of a covered text a report quotes, in characters. */
export const coveredQuoted = 40

// measure/card-insets.ts and checks/frame/card-insets.ts

/**
 * CSS px a card's top and bottom insets may differ by before `card-insets` reports them unequal: its first and last
 * lines of text are of different styles, whose line boxes sit up to a pixel or so off the box edges that place them.
 */
export const cardInsetSlack = 2
/** Steps per CSS px `cardInsets` rounds its insets to: tenths of a pixel. */
export const cardInsetSteps = 10
/**
 * CSS px a block's content height may be off a whole number of its lines and still count as lines of one height, and a
 * block's edge may be off the place its first or last line could be and still be taken as that line's (`cardInsets`):
 * the layout rounds text boxes and block edges to its own units.
 */
export const uniformLineSlack = 0.5
/**
 * The furthest a block's edge may be from where a first or last line's box would end, grown about its text, and still be
 * taken as that line's edge (`cardInsets`), as a fraction of the line height: far enough for text set off its line's
 * middle by its face's metrics, not so far that a block held taller than its line (a `min-height`) has its blank foot
 * taken as its line's.
 */
export const lineEdgeReach = 0.5

// measure/frames/merged.ts

/** The smallest box, CSS px either way, whose edge can lie against its frame's: smaller is an icon or a mark. */
export const mergedEdgeLeast = 8
/** Closer than this, CSS px, a box's edge lies against its frame's inside, and they read as one line. */
export const mergedEdgeReach = 1

// measure/frames/padding.ts

/**
 * Closer than this, CSS px, a line of text touches the side of the box that frames it (a group, a card): nothing pads
 * it. The kit sets content in by a space step or more, so a pixel of rounding never reaches it.
 */
export const framePaddingFloor = 2
/** How many characters of a text touching its frame a report quotes. */
export const framePaddingQuote = 40
/** Steps per CSS px a report rounds that text's inset to: tenths of a pixel. */
export const framePaddingSteps = 10

// checks/frame/opening.ts

/** The frame a zoomable renderer must open fitted in: about a VS Code tab at full width, and a phone. */
export const openingFrame = {height: 650, phoneHeight: 700}
/** Rounding slack in a measured text size, CSS px. */
export const floorTolerance = 0.05
/**
 * How far above the floor a canvas opened at it may draw its smallest visible text: the floor also counts text that
 * fades in later (a status tab, say), which can be a little smaller than what is drawn as it opens.
 */
export const floorReach = 1.25

// checks/style.ts

/** Theme tokens a smaller text may never go below; `font-size-xs` and labels are 12px, and existing kit text uses 11px. */
export const textFloor = 11
/** How far apart two colors may be (RGB distance, 0–255 channels) and still be the same theme token's. */
export const colorTolerance = 4

// checks/support.ts

/** Most problems a check reports one by one; the rest are counted (`… and n more.`). */
export const limit = 10

/** Most IDs one problem names; the rest go unnamed. */
export const namedIds = 3

/** Most items one problem names; the rest are elided (`…`). */
export const namedItems = 5

// measure/accents/hues.ts

/** Least chroma (0–255, scaled by alpha) a color needs to read as a hue rather than a neutral. */
export const leastChroma = 10
/** How far, in degrees of hue, a color may be from an accent family's hue and still be that family's. */
export const hueTolerance = 30

// measure/craft/boxes.ts

/** Closer than this, in CSS px, two boxes touch. */
export const touchingGap = 1.5
/** Box sides must overlap by more than this, in CSS px, to face each other. */
export const facingOverlap = 4

// measure/entities.ts

/** The renderer kit's stage padding when the host sends no `stage-inset`, CSS px: the space content may start below the top. */
export const stagePadding = 12

// measure/growing.ts

/** How far, CSS px, an element's box may move or resize when growing marks widen and still count as unmoved. */
export const growingTolerance = 0.5

// measure/hidden-lines.ts

/** Colors further apart than this (in any 8-bit channel) tell two lines apart: a change hue and the neutral edge, say. */
export const lineColorsApart = 48
/** A shared stretch longer than this (CSS px) hides one: shorter is where two lines meet or cross. */
export const hiddenLineLongest = 12

// measure/in-view.ts

/** A name this much in view shows whole: a hundredth less allows for edges that fall between pixels. */
export const wholeInView = 0.99
/** A status this little in view shows none of itself: a hundredth allows for an edge pixel's antialiasing. */
export const noneInView = 0.01

// measure/labels.ts

/** The tallest a chip, bar or button is, in CSS px: anything taller is a panel, whose text isn't centred in it. */
export const centredLabelTallest = 48
/**
 * How far apart the room above and below the capitals may be, in CSS px: half a pixel, the capitals a quarter pixel
 * off centre (half a device pixel at 2×), with room for layout's rounding to 1/64px.
 */
export const labelTolerance = 0.55

// measure/pane-marks.ts

/** How far, in CSS px, an edge's box may lie inside or outside its item's and still be that item's edge. */
export const edgeSlack = 4
/** The tallest a chip, pill or tag is, in CSS px (its status tab included): anything taller is a card. */
export const tallestChip = 48

// measure/pixels.ts

/** The tallest (or, across, widest) box whose centred contents are held to whole pixels: a bar, chip or button. */
export const wholePixelLargest = 48
/** The widest gap a centred child keeps from the box's edge: farther, it isn't centred in a control but laid out. */
export const widestGap = 16

// measure/region-insets.ts

/**
 * The least room, in CSS px, between a region's edge and the line boxes of text of several lines inside it: above and
 * below, and before its lines, where a block of text reads as set in from the tint (a card's own inset is more).
 */
export const regionInset = {block: 2, inline: 4}
/** How far an outline's offset may sit short of its width and still count as drawn inside its box: float noise. */
export const offsetSlop = 0.01
/** How far a line's box may reach past its region's and still count as inside it: a client rect's rounding. */
export const rectSlop = 0.5
/** How far short of `regionInset` a gap may fall and still pass: half a device pixel's antialiasing at 2x. */
export const insetSlop = 0.25

// measure/styles/edges.ts

/** The least alpha a fill, border, outline or shadow needs to draw a hard edge: fainter, it's a wash with no edge to see. */
export const hardEdgeAlpha = 0.01
/** How many of a flex or grid container's items must draw hard edges for its gaps to fall between two of them. */
export const hardEdgedItems = 2

// measure/subject-icons.ts

/** How many ancestors up an icon's word may be: past a wrapper that holds only the icon, to the line it leads. */
export const wordReach = 3

// measure/surfaces.ts

/** Lines shorter than this in both directions, in CSS px, are an icon's or a swatch's, not an edge. */
export const surfaceEdgeShortest = 24
/** The tallest a band or label surface is, in CSS px: anything taller is a panel. */
export const surfaceTallest = 48

// measure/surfaces/strokes.ts

/** Points sampled along a shape to tell whether it encloses any area. */
export const enclosureSamples = 16
/** How far, in user units, a sampled point may stray from a straight line through the others. */
export const straightnessTolerance = 0.5

// measure/surfaces/text.ts

/** How far, in CSS px, a band's sides may fall short of its unit's inner sides. */
export const bandReach = 1.5

// checks/frame/stage-frame.ts and measure/stage-frame.ts

/** The stage padding, CSS px, when the host sends no `stage-inset`: the kit's (`--projections-space-3`). */
export const stagePaddingFallback = 12
/** CSS px of rounding an edge or a scroll length may take before it counts as reaching the frame or scrolling. */
export const frameSlack = 1
/** The frame height, CSS px, `stage-frame` measures in: a pane a host sizes, as `opens-fitted` opens in. */
export const stageFrameHeight = 650
/** ms the host's selection takes to reach a renderer and be revealed: the SDK reveals it on the next frame. */
export const revealWait = 100

/**
 * How far, CSS px, a grid's tracks and every gutter between them may run past its content box and still count as
 * fitting it (`columnEnd` in measure/stage-insets.ts): tracks resolve to fractions of a pixel.
 */
export const gridTrackSlack = 0.5

/**
 * The fewest hexadecimal digits a run is that the probe reads as an opaque hash, which breaks nowhere inside: the kit's
 * `hashMinLength` (an MD5 is 32, a Git commit 40 and a SHA-256 digest 64).
 */
export const hashMinLength = 32

/** How many digits of a hash too long for a line the kit shows before its ellipsis: the kit's `hashShownLength`. */
export const hashShownLength = 12

// Shared by checks and measures

/** An alpha or opacity at or below this paints nothing to see. */
export const faintAlpha = 0.01
/** An alpha above this is opaque. */
export const opaqueAlpha = 0.99
/** Float noise in a computed CSS length or offset: one within this of zero is none. */
export const cssSlop = 0.01
/** Half a CSS px, a client rect's rounding: boxes this far past each other still meet or contain each other. */
export const pixelSlop = 0.5
/** Hexadecimal, as `#rrggbbaa` writes a color's channels, and a channel's (and an alpha byte's) largest value. */
export const hexRadix = 16
export const channelMax = 255
/** Decimal, as CSS writes a `z-index`. */
export const decimalRadix = 10
/** A whole as a percentage. */
export const percent = 100
/** Lengths a failure reports are rounded to hundredths of a CSS px. */
export const pixelPrecision = 100
/** Progress a failure reports is rounded to thousandths. */
export const progressPrecision = 1000
/** Progress halfway through a comparison: change emphasis and status are on screen. */
export const midway = 0.5
/** The progresses an animated comparison is sampled at through its transition, and its start, middle and end. */
export const animatedSamples = [0, 0.25, 0.5, 0.75, 1]
export const scrubSamples = [0, 0.5, 1]
/** ms a legend or summary message, which travels beside the paint acknowledgement, is given to arrive. */
export const messageWaitMs = 50

// checks/accents.ts

/** The most step ends an accent check visits through an animation, spread across it. */
export const accentStepSamples = 8

// checks/comparison/scales.ts

/** Decimal places a scale's factor is written to. */
export const factorDigits = 3

// checks/comparison/status.ts and steps.ts

/** The most step ends a comparison check visits; a longer comparison is sampled evenly (and always its last). */
export const sampledSteps = 12
/** The most times a check waits for the frame to reach the height the renderer asked for; one that asks none, this many. */
export const sizeAttempts = 60
export const heightlessAttempts = 4
/** How far either side of a step's end its hold is checked: a `share` (one over it) of the closest steps' spacing, at most `most`. */
export const holdDelta = {most: 0.003, share: 12}
/** ms a held frame is watched to see it stays still. */
export const holdWatchMs = 250
/** Step progress is rounded to a millionth, so seeking either side of an end lands where it says. */
export const stepPrecision = 1e6

// checks/comparison/support.ts

/** Characters of an entity's text, and of its paint, a failure quotes. */
export const quotedText = 60
export const quotedPaint = 300

// checks/craft.ts

/** A unit is dense with chips past `many` of them, or from `some` when it has less than `textPerChip` characters of text each. */
export const denseChips = {many: 6, some: 4, textPerChip: 15}

// checks/runner.ts

/** The settings a check run takes by default: how many entities a frame shows at most, and a phone's width, CSS px. */
export const defaultSettings = {maxEntities: 14, phoneWidth: 390}

// checks/style.ts

/** A style check lists this many times `limit` lines before counting the rest. */
export const styleLineLimits = 3
/** How far, CSS px or weight units, a font size, weight, space, radius or border may be from a token and still be it. */
export const styleSlop = {size: 0.25, weight: 0.5, space: 0.5, radius: 0.5, border: 0.25}
/** How much more opaque than its token a faded token's color may be. */
export const fadedAlphaSlop = 0.02
/** Two tokens closer than this are too alike to tell a mix of them from either. */
export const tokenMixSpan = 8
/** A mix of two tokens needs more than `least` of one and less than `most`: nearer either end, it is that token. */
export const mixWeight = {least: 0.02, most: 0.98}

// checks/support.ts

/** How long `until` waits for its condition, and how often it asks, ms. */
export const untilTimeoutMs = 1500
export const untilPollMs = 30

// measure/accents/edges.ts

/** A box whose borders draw at least this many sides in one accent family is ringed in it. */
export const ringSides = 3

// measure/accents/hues.ts

/** Hue sectors: six of 60 degrees, the green and blue ones starting two and four sectors round from red. */
export const hueSector = {count: 6, degrees: 60, green: 2, blue: 4}
/** Degrees in a full turn. */
export const fullTurnDegrees = 360

// measure/dashes.ts

/** A dashed border's dash is about this many of its widths. */
export const dashWidths = 3

// measure/frames/sides.ts

/** A cell this much shorter than its row, CSS px, still spans it. */
export const rowCellSlack = 2.5
/** A container needs at least this many rows to read as rows. */
export const fewestRows = 3

// measure/opening.ts and checks/frame/opening.ts

/** The most entities outside the view, or cut short, an opening measure lists. */
export const openingListed = 5

// measure/pixels.ts

/** How far off a whole pixel, CSS px, a gap may be and still be whole, and two gaps still equal. */
export const wholePixelSlop = 0.02
/** Children smaller than this, CSS px, are too small to tell whether they are centred. */
export const smallestCentred = 4

// Shared by measures

/** Lengths a measure reports to a check are rounded to tenths of a CSS px. */
export const tenthPrecision = 10
/** Opacities a measure reports are rounded to hundredths. */
export const opacityPrecision = 100
/** A fill or border fainter than this is a wash, not a surface or a label's edge. */
export const tintAlpha = 0.05
/** Characters of an element's words, and of a line of text, a measure quotes. */
export const quotedWords = 40
export const quotedLine = 80
/** The most findings of one kind a measure lists. */
export const listedFindings = 20
/** Font weights: normal (CSS's default), and the least that reads as bold. */
export const normalWeight = 400
export const boldWeight = 600
/** A color's red, green and blue channels, before its alpha. */
export const rgbChannels = 3
/** Blink lays out in sixty-fourths of a CSS px: lengths within one of a whole pixel are it. */
export const layoutUnitsPerPx = 64

// measure/craft.ts and measure/craft/*

/** A selectable box counts as half a chip toward a unit's density. */
export const selectableBoxWeight = 0.5
/** The chips a dense unit's failure names as examples. */
export const craftExamples = 3
/** A pill is at most this many of its font size tall, and narrower than this share of its unit. */
export const pillLines = 2.6
export const pillWidthShare = 0.9
/** Text runs are grouped into lines by their middle, in 2 px bands: the sum of top and bottom over this. */
export const lineBandDivisor = 4
/** A line mixes treatments with color and one more, or with any three. */
export const mixedTreatments = {withColor: 2, any: 3}
/** Text whose channels spread this far apart (of 255) is a hue, not a neutral. */
export const huedSpread = 24

// measure/growing.ts

/** The most elements a growing mark's shifts list. */
export const growingListed = 12

// measure/hidden-lines.ts

/** A line fainter than this opacity is too faint to hide another. */
export const faintLineOpacity = 0.2
/** The side, CSS px, of the cells a line's points are found by. */
export const lineCell = 4

// measure/interaction.ts

/** The background is probed on a grid of this many divisions each way, inside the view's edges. */
export const backgroundGrid = 16

// measure/labels.ts

/** A surface taller than this many lines is stretched by its row, not sized to its text. */
export const stretchedLines = 1.5

// measure/overflow.ts

/** The most elements overflowing the page a measure lists. */
export const offendersListed = 5

// measure/rings/*

/** The most descendants a ring measure looks through for content over its ring, and for an edge inside it. */
export const scannedChildren = {ring: 400, edge: 300}
/** Content this near the unit's edge, CSS px (just inside a 1 px border), hides the ring there. */
export const ringBorderGap = 1.5
/** A child at least this share of a wrapper's width and height, with an edge of its own, is the card it holds. */
export const wrappedCard = {width: 0.85, height: 0.6}
/** The most ancestors a unit's edge is compared with, looking for one around it. */
export const ancestorSteps = 8
/** An edge this near, CSS px, around or inside a unit's is a second edge round its ring; inside, past `innerEdgeLeast`. */
export const concentricGap = 8
export const innerEdgeLeast = 3
/** Each corner's two sides, top-left, top-right, bottom-right then bottom-left, as indices of [top, right, bottom, left]. */
export const cornerSides: readonly (readonly [number, number])[] = [
  [0, 3],
  [0, 1],
  [2, 1],
  [2, 3],
]
/** A closed shape covering at least this share of an SVG unit is the shape its ring follows. */
export const unitShapeShare = 0.6

// measure/select-controls.ts

/** The most items whose hover paint changes a measure lists, and the most targets hovered in each. */
export const hoverListed = 40
export const hoverTargets = 8

// measure/stage-insets.ts

/** A fill at least this opaque, and not the stage's, is a surface. */
export const solidFillAlpha = 0.5

// measure/text-breaks.ts

/** Characters either side of a line break a finding quotes. */
export const breakQuote = 12
/** `.at()`'s position of a text's last character but one. */
export const charBeforeLast = -2
