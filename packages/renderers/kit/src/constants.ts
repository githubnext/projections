// The kit's sizes, thresholds and limits, each named and documented once (docs/maintainers/linting.md#rules-of-our-own).
import type {Window} from './stages.js'

/**
 * The least share of a passage's word characters a word diff must keep for `proseDiff` to draw it as runs: below it,
 * most of the passage changed, and interleaved fragments read worse than the old passage struck through and the new
 * one after it. Measured against the shorter of the two passages (`isRewrite`).
 */
export const proseKeptShare = 0.45

/**
 * How alike a removed and an added list item must read for `listDiff` to pair them as one reworded item: the share of
 * the shorter item's word characters a word diff of the two keeps (`itemLikeness`).
 */
export const listPairedShare = 0.5

/**
 * The most items either list may have for `listDiff` to align them item by item; past it, the lists are compared as
 * wholes (every item that differs removed or added), since alignment takes time in the product of their lengths.
 */
export const listDiffMaxItems = 1000

/**
 * The most tokens (words, spaces, punctuation) either passage may have for `proseDiff` to align them word by word, as
 * the SDK's `wordDiff` allows; a longer passage is drawn as a rewrite.
 */
export const proseDiffMaxTokens = 2000

/**
 * The most removed and added items `listDiff` compares for rewording (`pairRewords`), each comparison a word diff: past
 * it, the items left are drawn removed and added, so two long unrelated lists never take seconds to draw.
 */
export const listPairComparisons = 4000

/**
 * How much crossing work one routing pass spends polishing its routes, in samples walked (`crossingWork.walked`: both
 * routes' samples for each pair whose bounds meet): a corridor between cards, tracks ordered to cross least,
 * converging routes untangled, trunks swapped and hidden lines moved off. Each weighs a route against the others it
 * may cross, so around hubs hundreds of long routes share (a module every example calls, a variable every resource
 * reads) the work grows with the square of their routes, and a graph of thousands of relationships took minutes.
 * Past it, the routes not yet built take one S where it is clear and ELK's course elsewhere, runs sharing a gap still
 * take tracks of their own in the rule's order, and the gap still grows for them: every route is drawn, with less
 * polish. The heaviest graphs the kit lays out in full (a monorepo's 592 imports, a hub-heavy module graph) walk at
 * most about half of it.
 */
export const routePolishSamples = 300_000_000

/** Sample spacing, in layout units, of the routes `separateBundles` counts crossings of. */
export const bundleSampleSpacing = 8

/** How near, in layout units, a crossing of bundled routes may come to a point they share before it counts. */
export const bundleCrossingRadius = 6

/** The cell, in layout units, crossings of bundled routes are counted in: crossings this close are one place. */
export const bundleCrossingCell = 4

/** How many crossings elsewhere one crossing of routes into or out of one card outweighs when bundles are ordered. */
export const convergingCrossingWeight = 1000

/** The least presence (`rowPresence`) a table row or a group's heading is drawn at; at or below it, it is absent. */
export const tablePresentFrom = 0.01

// policy/emphasis.ts

/**
 * The emphasis a change needs to be drawn (`isDrawn`, above `drawn`) and to be said to assistive technology
 * (`isAnnounced`, from `announced`), and the opacity below which a fading item isn't drawn at all (`isShown`, above
 * `present`).
 */
export const emphasisThresholds = {drawn: 0.01, announced: 0.05, present: 0.001} as const

// arrowhead.ts

/**
 * The one arrowhead every kit renderer draws: an equilateral triangle with
 * slightly rounded corners. Its rounded tip touches the target exactly, and
 * the relationship's shaft ends at the middle of its flat base, so the stroke
 * never reaches the point. Every unit is in the drawing's own coordinates, so
 * heads scale with the graph's zoom like its strokes.
 */

/** From the rounded tip to the flat base, along the head's axis. */
export const arrowHeadLength = 8.5
/** Radius of the head's rounded corners. */
export const arrowHeadCornerRadius = 1.25

// card-icons.ts

/**
 * A card icon's box, in card units: `size` square, `gap` before the kind line's text, and `ink`, Lucide's margin
 * inside its 24-unit box at that size, which the box is pulled left by so the glyph lines up with the text below it.
 */
export const cardIconMetrics = {size: 14, gap: 5, ink: (14 * 2) / 24} as const

// card-text.ts

/**
 * Graph card text in card units at the type scale's default extra-small size (12); a theme with another size scales
 * the advances (`textScale`, its size over 12). Advances are rounded up from Projector Mono's 0.62 em (7.44) and
 * Projector Sans's average (6.1 regular, 6.3 semibold), so text never needs more room than a card makes for it.
 */
export const cardTextMetrics = {
  /** Space between a card's sides and its text. */
  inset: 16,
  /** Space a comparison's centred status keeps from the card's sides; a status wider than the rest is cut short. */
  footerInset: 8,
  /** Where a file card's text starts, after its icon. */
  fileInset: 40,
  /** Baselines from a card's top: its first line (the kind line, or a file's path), and the label under a kind line. */
  firstBaseline: 21,
  labelBaseline: 41,
  /** Space between the baselines of a label wrapped onto more lines (see `GraphCanvasProps.labelLines`). */
  labelLine: 16,
  /** Advance of a character of code (identifiers, versions, paths), of human text, and of a semibold label in sans. */
  monoAdvance: 7.5,
  proseAdvance: 6.6,
  labelAdvance: 7,
  /** Space between a kind line (and its note) and the detail at the card's right. */
  detailGap: 8,
  /** Most characters of a detail (a version) a card shows; longer ones end in an ellipsis. */
  detailLength: 14,
} as const
/**
 * The narrowest and widest graph card, in card units (the widest grows by an icon's room on a card with an icon, see
 * `GraphCanvasProps.icon`). A graph's cards share one width, what its longest card text needs between the two (see
 * `graphCardWidth`), so a graph of short names packs densely and its layers stay aligned;
 * text longer than the widest card holds is cut short with an ellipsis, and the card's tooltip has it whole.
 */
export const cardWidthRange = {min: 112, max: 216} as const
/**
 * A card's subtitle (see `GraphCanvasProps.subtitle`): human text under the label, `line` apart, its first baseline
 * `gap` under the text above it, on at most `lines` lines.
 */
export const subtitleMetrics = {line: 16, gap: 17, lines: 3} as const
/** Most characters of a kind line a boundary's heading shows; longer ones end in an ellipsis. */
export const kindLineLength = 25
/**
 * The wrap-before-truncating rule's line limit for a title (a graph card's label, a group's title): a title longer
 * than its line wraps between words onto up to this many lines, its box growing to hold them, and is cut only past
 * them (`cutKeepingEnd`). Three lines hold a sentence-long task name or a long dotted package ID
 * (`Microsoft.Extensions.DependencyInjection.Abstractions`) whole on the widest card, which stays wider than tall.
 */
export const titleLines = 3

// cut.ts

/**
 * The most of a cut line the end `cutKeepingEnd` keeps may take, the ellipsis aside: the rest is the text's start, so
 * a cut line still reads from where the text starts and ends where it ends.
 */
export const keptEndShare = 2 / 3

// content-start.ts

/** Room left between a view's edge and a card it no longer cuts, content units. (`content-start.ts`, `react/graph-canvas/framing.ts`). */
export const cutCardMargin = 8

// edge-arrows/boxes.ts

export const clearance = 12

// emphasis.ts

/** How much heavier than a border a graph's relationship line is drawn, at rest: every graph renderer's edges. */
export const graphEdgeWeight = 1.4

// fit.ts

/** The least a content-sized stage that pans and zooms is capped at, CSS px, however short the window. */
export const contentMinimumCap = 360
/** The space kept between a fitted drawing and a cover above it, CSS px. */
export const coverGap = 8

// graph-canvas/badges.ts

/**
 * A pill around one line of card text at the type scale's default size (12), aligned optically rather than by its box:
 * the space above a capital E's top, below its baseline, left of its stem and right of a last capital H's right stem is
 * about the same (to within a card unit: the pill is a whole number of them wide), with every edge on a whole card unit. The text's baseline is `baseline` under the
 * pill's top: Projector Sans's cap height is about 8.75 card units, which leaves about 4.25 above it and 4 below. Its
 * `padding` beyond the text's advance on each side is 3, which the glyphs' own side bearings (about 1 card unit) make
 * about 4 to their stems. Measured from rendered pixels with the renderer testing package's `opticalInsets`. See
 * `textPill`.
 */
export const pillMetrics = {height: 17, baseline: 13, padding: 3} as const
/**
 * Badge geometry: a pill's height, its text's inset, the gap between pills and the pitch of their rows; a highlight's
 * icon and the space after it; and the gap between quiet tags.
 */
export const badgeMetrics = {height: 16, inset: 6, gap: 4, row: 20, accent: 4, icon: 10, iconGap: 4, tagGap: 10}

// graph-canvas/compact-card.ts

/**
 * A compact card (see `compactCard`), in card units: one line `height` tall, its icon and its expander `inset` from
 * its sides, and `gap` between its text and its expander.
 */
export const compactCardMetrics = {height: 28, inset: 10, gap: 6} as const

// graph-canvas/fan-in.ts

/** The least room between two ports on a hub's in face, so each arrowhead stands apart from the next. */
export const hubPortSpacing = 12
/** The most a hub grows, as a multiple of its width: past that its ports close up again. */
export const hubGrowth = 4

// graph-canvas/focus.ts

/** Room around a focused item (its strokes, rings and arrowheads), in content units. */
export const focusMargin = 24

// graph-canvas/view-change.ts

/** How long the cards take to move to the new view, ms. */
export const viewChangeMs = 420
/** The least mix a view change's frame draws: its first frame is already under way, never exactly at its start. */
export const firstFrameMix = 1e-6

// graph-transition/collisions.ts

/** How far two boxes may overlap, in layout units, before they collide: touching faces don't. */
export const collisionTolerance = 0.5

// graph-transition/crossing.ts

/** The side of the square cells cards are found in by where they go, in layout units: about a card's width. */
export const crossingCell = 256

// graph-transition/frame-edges.ts

/**
 * The widest a fade's window reaches either side of its moment, as a share of progress: an item fades in or out over
 * at most this, however long its step's window (`stages.ts`, `graph-transition/frame-edges.ts`).
 */
export const fadeRadius = 0.055
/** How far, in layout units, a redrawn route may be dragged with its cards before it has faded out. */
export const redrawReach = 4

// graph-transition/geometry.ts

/**
 * Below this an entity is invisible, so it is omitted from the frame. The
 * threshold also keeps presence free of floating-point boundary artefacts,
 * which would otherwise make a transition and its mirror disagree by one frame.
 */
export const VISIBLE = 1e-6

// layout/back-edge-runs.ts

/** Space between a back edge's runs or lanes and another route beside it. */
export const laneSpacing = 8
/** Space a back edge's run keeps from a card it passes. */
export const runClearance = 10
/** A boundary's heading band (see `boundaryPadding`), which back edges keep clear of. */
export const headingBand = 52

// layout/blocks.ts

/** The fewest siblings wrapped into a block: fewer stand in their layer's row, as wide as a few cards. */
export const blockMinimum = 6
/** Space between the cards in a block, and between them and its edge. */
export const blockGap = 16
/** A block's padding round its cards: room for its caption above them. */
export const blockPadding = {top: 40, side: 16, bottom: 16}
/** How much wider than deep (across the layers, then along them) a block's grid aims to be. */
export const blockAspect = 3

// layout/elk-run.ts

/** An empty boundary's height: its heading band and its footer. */
export const emptyBoundaryHeight = 52 + 24

// layout/layout-graph.ts

/** Above this many cards, a graph with boundaries grows its layer gap only once (see `layOutFitting`). */
export const compoundGrowthLimit = 80
/** Crowding, in pixels, a layout lets be rather than grow its layer gap for. */
export const redoneAbove = 0.5
/** Recent layouts kept by input, so a new step order or direction reuses them instead of laying out again. */
export const recentLimit = 24

// layout/model.ts

/** The width of a card laid out without one of its own; `GraphCanvas` sizes cards to their text (`graphCardWidth`). */
export const cardWidth = 200
/** The band at the bottom of every card in a comparison reserved for its change status, so status never resizes a card. */
export const cardFooterHeight = 18

// layout/placement.ts

/** Most a layout grows its layer gap to fit parallel runs that share one. */
export const layerGapGrowth = 60
/** How many times a layout grows its layer gap: a grown gap can move routes so that they need a little more. */
export const layerGapAttempts = 3
/**
 * Above this many cards, a growth of the layer gap that leaves crowding as it was stops the growing (see
 * `layOutFitting`). A small graph's next growth may still relieve it, and costs little to try.
 */
export const unrelievedGrowthLimit = 80
/** Space a route keeps from a card it passes (ELK `spacing.edgeNode`). */
export const edgeNodeSpacing = 20
/**
 * Space ELK keeps between cards in a layer (ELK `spacing.nodeNode`), and between a card with no relationships and what
 * it is placed beside (see `placeUnlinked`). ELK's placement at this spacing decides each card's layer, order and
 * column; a graph on a grid then spreads its columns to `columnGap` (see `snapToGrid`), which leaves those decisions
 * as they are.
 */
export const nodeSpacing = 24
/** The root's padding on every side. */
export const rootPadding = 32
/**
 * Graphs with more relationships than this are placed in one ELK run, with Brandes–Köpf's balanced placement and no
 * ordering pass (see `layOut`), so the largest graphs open as fast as they did before the tidier placement.
 */
export const alignedEdgeLimit = 300

// layout/routing/clearance.ts

/** Room kept between a direct S and any card it passes. */
export const routeClearance = 8
/** The side of the square cells cards are indexed in, in layout units: about a card's width. */
export const routingCellSize = 256

// layout/routing/converge.ts

/** Staggers tried per route converging on one card; ordinary cards settle well within it. */
export const staggerBudget = 3
/** The most staggers one card gets, however many routes converge on it. */
export const staggerLimit = 48

// layout/routing/unhide.ts

/** The most places a route's run is tried at to move it off another's. */
export const unhideAttempts = 12

// layout/self-loops.ts

/** How far a card's first self-loop's ends lie either side of its middle. */
export const loopHalf = 8
/**
 * How far apart a card's self-loops are: each further one's ends lie this much further either side of the middle and it
 * reaches this much further out, so its stubs, arrowhead and arc stay clear of the loops inside it.
 */
export const loopSpacing = 6
/** Space a self-loop keeps from a neighbouring card. */
export const loopClearance = 10
/** How far a self-loop's ends stay from its card's corners. */
export const loopInset = 4

// layout/wraps.ts

/**
 * The most columns a row of a wrapped layer takes. Six is where a layer of alike cards already wraps into a block
 * (`blockMinimum`), and keeps a row of the kit's widest graph cards (`cardWidthRange`), a column gap apart, about 1,600
 * units wide. It is a count, not a width, so a card keeps its cell when the other revision's cards are a different width.
 */
export const wrapAcross = 6

// mass-fold/model.ts

/**
 * The fewest sibling items removed (or added) together that fold into one card: twice a sibling block's
 * `blockMinimum`, two full lines of its tray, past which more cards add height without saying more than their count.
 * It is also where a stack of removed database tables alone outgrows a frame: on one schema, 48 removed tables drew a
 * frame 81,546 px tall, about 1,700 px a table, so a dozen pass the 20,000 px most hosts render.
 */
export const massFoldMinimum = 12

// palette.ts

/** How many colors the generated palette has to choose from. */
export const paletteSlots = 16
/** How far (OKLab ΔE) a palette slot keeps from the language colors in use. */
export const paletteClearance = 0.06
/** How near (OKLab ΔE) two language colors are to read as one: TSX drawn as TypeScript, not Python's blue beside it. */
export const paletteAlike = 0.02
/** How far (OKLab ΔE) a calm slot must stand from the colors in use before the change-hued slots are considered. */
export const paletteDistinctClearance = 0.09

// react/absent.tsx

/** At most this many missing inputs are named in an absent state. */
export const absentNamed = 3

// react/breakable.tsx

/** Segments at least this long are set whole, cut with an ellipsis where a line is narrower (see `BreakableText`). */
export const longSegment = 12

// diff-card/metrics.ts and diff-card/lines.ts

/**
 * The most lines a diff card's changed field value takes, its old and new sides together, by the wrap-before-truncating
 * rule: a change wraps whole onto up to this many, the card growing to hold them, then onto the part that differs whole
 * (what both sides share at their start and end left out), and only past that is the part that differs cut. Twice a
 * value's `valueLineLimit` (6), so a long expression with a condition added at its end (a Terraform `count` gate) shows
 * the condition.
 */
export const changedValueLines = 12

// wrap.ts

/**
 * The fewest hexadecimal digits a segment is that `isOpaqueHash` reads as a hash (a digest, a commit, a checksum): an
 * MD5 is 32, a Git commit 40 and a SHA-256 digest 64. Shorter runs (a short commit, a color) are ordinary words.
 */
export const hashMinLength = 32
/**
 * How many of a hash's digits show when it doesn't fit whole even on a line of its own, before its ellipsis: its start
 * identifies it, and a stable length reads the same at every width (`wrapText`, and `BreakableText`'s `pk-hash`).
 */
export const hashShownLength = 12

// react/components.tsx

/** How much of an SVG status line's width lies before its `x`, by its anchor: none at the start, half in the middle, all at the end. */
export const textAnchorShare: Record<'start' | 'middle' | 'end', number> = {start: 0, middle: 0.5, end: 1}

// react/diff-components.tsx

/** Most characters a changed value shows by default (`ValueChange` `limit`); longer ones end in an ellipsis. */
export const valueChangeLimit = 48

// react/drag-pan.ts

/** How far, CSS px, a pointer moves before a press on the stage becomes a drag that pans it rather than a click. */
export const dragPanThreshold = 4
/** How far, CSS px, an arrow key pans a stage that pans by dragging. */
export const keyPanStep = 40

// react/fit.ts

/** How long a paint acknowledgement waits for the frame to take the height asked for, ms: a host may never resize it. */
export const arrivalTimeout = 1000

// react/graph-canvas/block-tray.tsx

/** The caption's baseline below the tray's top edge: centred in the band above the cards. */
export const captionBaseline = 24

// react/graph-canvas/card-change.tsx

/**
 * The corner radius a graph card's shape is drawn with, in card units, where the theme's radius (`rx` in CSS,
 * `--projections-radius`) doesn't reach: a shape's CSS `rx` wins over it.
 */
export const cardCornerRadius = 6

// react/graph-canvas/card-icon.tsx

/** How far a 12px line's cap height is centred above its baseline (Projector Sans's capitals are 0.729 em): an icon's middle sits there. */
export const capMiddle = 4.4

// react/graph-canvas/card-lines.tsx

/** How far a renamed card's old name rises out, and its new one rises in from below, as they crossfade. */
export const relabelRise = 8
/** Fewest characters a kind line keeps beside its detail (see `kindText`), and of a note shown: with less room, the note is left to the tooltip. */
export const minimumKind = 6
export const minimumNote = 4

// react/graph-canvas/edge-origins.tsx

/** The radius of an edge's origin dot, in the drawing's units. */
export const edgeOriginRadius = 2.6

// react/graph-canvas/entity-card.tsx

/** The expander a card that opens or closes a group draws in its top-right corner: its size and inset. */
export const expanderMetrics = {size: 14, inset: 10}

// react/graph-canvas/framing.ts

/** Space between the frame and a fitted graph, CSS px, unless the host sets a `stage-inset` across. */
export const graphPadding = 16
/** Room for strokes, rings and arrowheads past the cards, content units. */
export const strokeRoom = 12

// react/graph-canvas/props.ts

/**
 * The playback pace graph canvases read best at, for `capabilities.pace`:
 * cards travel and fade over most of each step, which needs time to follow.
 */
export const graphCanvasPace = {stepMs: 1800}
/** Most entities a graph lays out; beyond this the canvas asks for a narrower view. */
export const graphEntityLimit = 500

// react/shell/kit-renderer.tsx

/**
 * The height a state drawn in place of the renderer (an absent revision's, or a comparison's without changes) asks a
 * host that sizes its frame to the content for, CSS px.
 */
export const stateHeight = 320

// routes/courses.ts

/** How far, in layout units, two routes may run so before one hides the other: a crossing or a meeting is shorter. */
export const hidingLength = 12

// routes/crossings.ts

/** Segments per run when a route is tested against another: each run's bounds rule it out at once. */
export const crossingChunk = 16
/** Runs per group, with the group's bounds: long routes are mostly far from each other. */
export const crossingGroup = 8
/** How far route bounds are widened: samples along one line (a track two routes share) differ by rounding, and must still meet. */
export const crossingBoundsMargin = 1e-6

// routes/ports.ts

// Where routes meet one side of a card.

/** Most space between the ports of neighbouring routes on one side of a card. */
export const portSpacing = 16
/** Least distance from a port to the corners of its side. */
export const portInset = 16

// routes/s-bend.ts

/**
 * The largest radius of a route's turns, in drawing units (CSS px at a zoom of 1): wide enough to read as one
 * drafted S, tight enough that layers stay close (see `layerGap`).
 */
export const routeRadius = 20
/** Shortest straight stub leaving a source before a route turns. */
export const routeTail = 8
/**
 * Shortest stretch a route draws, in drawing units: a shorter stub, run or span (the slivers floating-point joins
 * leave) has no direction to read, so it is absorbed into its neighbour.
 */
export const shortestStretch = 0.5

// routes/tracks.ts

/** Space between the crossing runs of S routes that share a gap and would otherwise lie on one another. */
export const trackSpacing = 10

// splines.ts

/** Fractions of a route's length closer than this are the same breakpoint. */
export const cutTolerance = 1e-6

// stages.ts

// zoom.ts

/**
 * Zoom as a multiple of the fitted scale: 1 fits everything (the minimum, and
 * the opening view unless that draws text below `openingFloorPx`), each Zoom in or out multiplies or divides by `step`, and
 * the most is `max` times the fit or `readable` (CSS px per content unit),
 * whichever is larger, so a fit too small to read can always be zoomed to a
 * legible size.
 */
export const zoomLimits = {max: 4, step: 1.5, readable: 2}
/** Rounding slack in a measured text size, CSS px: the opening check's tolerance. */
export const floorTolerancePx = 0.05
/**
 * The dot grid behind zoomable content (the kit's `pk-dot-grid` class on the scroll container): a dot every `units`
 * content units, so it is drawn `units * scale` CSS px apart and moves with the content as it pans and zooms; it fades
 * out between `fade.from` and `fade.to` CSS px apart, before it is dense enough to be noise.
 */
export const dotGridSpacing = {units: 16, fade: {from: 10, to: 5}}

/**
 * How near a shared point two routes converging on one card may pass without crossing there (`routesCross`'s
 * `radius`), px: two routes from one source part from one port, so they may run close for longer than routes from two.
 */
export const convergeSharedSourceRadius = 6

/** How near a shared point two routes from different sources may pass without crossing there, px (see above). */
export const convergeRadius = 3

/** How far a route's first point may lie from its segment's start and still leave from that port, px (`keepsPort`). */
export const portTolerance = 0.5

// tolerance.ts

/**
 * Half a layout unit (half a CSS pixel at scale 1): two positions, widths or offsets closer than this are the same
 * one, apart from layout's rounding.
 */
export const pixelTolerance = 0.5
/** Float rounding in layout arithmetic: a sum within this of a bound counts as on it. */
export const layoutEpsilon = 1e-6
/**
 * Float rounding in quantities near one: a segment's parameter, a turn's cross product of unit vectors, a palette score.
 * A difference within this is rounding, not a real one.
 */
export const roundingEpsilon = 1e-9

// layout/back-edge-ports.ts

/** How finely back-edge port offsets are tried, in layout units. */
export const portSlotStep = 0.5

// layout/routing/trunk-moves.ts

/** How far apart, in layout units, the places a trunk is tried at step out from where it is. */
export const trunkMoveStep = 0.5

// splines.ts

/** The parameter halfway along a cubic segment, where `splitSpline` cuts it in two. */
export const curveMiddle = 0.5

// graph-transition/crossing.ts

/** The sharpest turn, in degrees, a morph may make at a joint between its curves and still read as one smooth line. */
export const smoothKinkDegrees = 0.5

// stages.ts

/** Window for rows a comparison does not place in any step. */
export const unscheduledWindow: Window = {time: 0.5, radius: 0.16}

// react/zoom.ts

/** The fraction of a view's extent at its middle: where a view with nothing to scroll keeps its centre. */
export const viewCentre = 0.5

// react/graph-canvas/graph-link.tsx

/** The least opacity at which a card is an obstacle that routes keep clear of: drawn more than half in. */
export const obstacleOpacity = 0.5

// palette.ts

/**
 * Preferred palette slots for common non-language categories, so JSON, YAML
 * or Markdown is usually the same color from one repository to the next.
 * Others prefer a slot from a hash of their key.
 */
export const preferredSlots: Record<string, number> = {
  JSON: 2,
  'JSON with Comments': 2,
  JSON5: 2,
  YAML: 3,
  Markdown: 7,
  MDX: 7,
  TOML: 9,
  XML: 6,
  SVG: 14,
  Text: 16,
  'Ignore List': 12,
  '.png': 12,
  '.jpg': 12,
  '.jpeg': 12,
  '.gif': 12,
  '.webp': 12,
  '.ico': 12,
  '.lock': 15,
  '.wasm': 5,
  none: 13,
}
/** FNV-1a's 32-bit offset basis and prime, for a stable slot per key. */
export const fnvOffset = 0x811c9dc5
export const fnvPrime = 0x01000193
/** sRGB's transfer curve, from an encoded channel to linear light: the linear segment's end and slope, then the curve's offset, scale and gamma. */
export const srgbTransfer = {threshold: 0.04045, slope: 12.92, offset: 0.055, scale: 1.055, gamma: 2.4}
/** Where each channel's two hex digits start in `#rrggbb`, and a channel's largest value. */
export const hexChannels = [1, 3, 5] as const
export const channelMax = 255
/** Hexadecimal, as a color's channels are written. */
export const hexRadix = 16
/** OKLab's matrices (Björn Ottosson's): linear sRGB to cone responses, then the cube-rooted responses to L, a and b. */
export const oklabCone = [
  [0.4122214708, 0.5363325363, 0.0514459929],
  [0.2119034982, 0.6806995451, 0.1073969566],
  [0.0883024619, 0.2817188376, 0.6299787005],
] as const
export const oklabFromCone = [
  [0.2104542553, 0.793617785, -0.0040720468],
  [1.9779984951, -2.428592205, 0.4505937099],
  [0.0259040371, 0.7827717662, -0.808675766],
] as const
/** The calm chart slots a category prefers before the brighter rest. */
export const calmSlots = [1, 2, 3, 4, 5, 6, 7, 8]
/** Categories a palette's legend lists with their swatches before the rest are one item. */
export const legendLimit = 14

// splines.ts

/** A cubic's degree: its Bernstein coefficients are 1, 3, 3 and 1, and a straight one's handles a third of the way along. */
export const cubicDegree = 3
/** Points each segment adds to a chain of cubics (two handles and its end), and a lone cubic's points (with its start). */
export const segmentPoints = 3
export const cubicPoints = segmentPoints + 1
/** Path data's coordinates are written to hundredths. */
export const pathPrecision = 100
/** How far apart `sampleSpline` samples a chain by default. */
export const sampleSpacing = 3
/** Straight steps a segment's length is measured in. */
export const lengthSteps = 8
/** Points of a chain of three segments or more, whose first and last (a tail stub and an arrowhead's lead-in) move wholly with their cards. */
export const endsPoints = 3 * segmentPoints + 1
/** Points of a chain of two segments or more, which may already end in a straight run along an arrowhead's axis. */
export const runPoints = 2 * segmentPoints + 1
/** How far off an arrowhead's axis a run's points may lie and still be on it. */
export const onAxisTolerance = 0.25

// routes/crossings.ts

/** How near two routes may pass a shared point and not cross there, by default. */
export const crossingRadius = 3
/** A route's segment bounds, packed four to a segment: its least and greatest x, then y. */
export const boundsStride = 4
export const boundsOffset = {minX: 0, maxX: 1, minY: 2, maxY: 3}

// edge-arrows/flowing.ts

/** A flowing curve needs a route of at least this many corners (its ends and two bends), and passes through its longest lanes, at most this many. */
export const flowingCorners = 4
export const flowingLanes = 4
/** A flowing curve's handles: at its ends, a share of the way to the next point, at most so long; at a lane, a share of the way either side, at most so long or half the lane and a pad. */
export const flowingHandles = {end: {share: 0.45, most: 64}, lane: {share: 0.7, most: 90, pad: 12}}
/** How far apart a flowing curve is sampled to check it against the cards. */
export const flowingSampleStep = 4

// graph-transition/morph.ts

/** Room a gapped bend keeps beyond its two bends while its cards close a gap; past it the bends scale down together. */
export const bendRoom = 4
/** How near an arrowhead's reach a route's last segment must be, and how near its axis its handles, to be a straight lead-in. */
export const leadInTolerance = 0.01
/** A redrawn route fades out over this first share of the move and in over the same last share. */
export const redrawFade = 0.35

// stages.ts

/**
 * A step's windows, as shares of its own: a restructure fades out and in this far from its centre over this much,
 * moving over the middle share; a step that only removes (or only adds) fades this far before (or after) its centre,
 * and moves this far after (or before) it, over the rest.
 */
export const stepWindowShares = {
  restructure: {fadeOffset: 0.8, fadeRadius: 0.2, moveRadius: 0.6},
  oneWay: {fadeOffset: 0.65, fadeRadius: 0.35, moveOffset: 0.35, moveRadius: 0.65},
}

// edge-arrows/box-edge.ts

/** A target at least this far below its source (and not straight under it) is entered from above, the route running down. */
export const downwardDrop = 40
/** How far a downward route's ends lean toward each other, as a share of the distance between the cards' centres, kept this far inside each card's sides. */
export const portSpread = 0.22
export const boxPortInset = 20
/** A box-edge route's handles: a share of the distance between its ends, between these lengths. */
export const boxHandle = {share: 0.35, least: 18, most: 64}
/** How far apart a box-edge route is sampled to check it against boundaries. */
export const boundarySampleSpacing = 4

// routes/s-bend.ts

/** A circular arc of angle θ as one cubic: its handles are `scale` × tan(θ / `angleDivisor`) of the radius long. */
export const arcHandle = {scale: 4 / 3, angleDivisor: 4}
/** Ends less than this far apart across are in line: no S is drawn between them. */
export const straightTolerance = 0.01
/** An S's band starts at most a quarter of the way along: its length divided by this. */
export const bandStartDivisor = 4
/** Room an S's middle keeps from either end of its band, for both turns, at most. */
export const middleMargin = 4

// layout and routing: shared

/**
 * A hundredth of a layout unit, the precision path data is written to (`pathPrecision`): points, offsets and lengths
 * closer than this draw the same, so layout and routing treat them as equal.
 */
export const routeTolerance = 0.01
/** A quarter circle as one cubic: its handles are this share of its radius long (4/3 × tan(π/8), rounded). */
export const quarterArcHandle = 0.5523
/** Points a corner takes: the one before it, the corner and the one after. */
export const cornerPoints = 3
/** `.at()`'s position of a list's last item but one. */
export const lastButOne = -2
/**
 * Packs a square cell's column and row into one number, a map key: each is shifted by `offset` to be non-negative
 * (cells up to about a million either side of the origin), and the column scaled by `stride`, past every row.
 */
export const cellPacking = {offset: 0x100000, stride: 0x200000}
/** Two routes from one source leave its port together, so they cross only if they pass a shared point further apart than this. */
export const siblingCrossingRadius = 6
/** Two runs that overlap by more than this along their line run beside each other. */
export const sharedRunOverlap = 2

// layout/back-edge-ports.ts

/** Narrower spacings a crowded face's ports fall back to after `portSpacing`, widest first. */
export const crowdedPortSpacings = [12, 8, 6]
/** How many of a face's half-widths a scan for free ports covers in `portSlotStep`s: twice the face, past its far end. */
export const portScanReach = 4

// layout/back-edge-runs.ts

/** A route with more than this many samples within half a lane of a run's line, between its ends, runs alongside it. */
export const besideSamples = 3
/** The most places a back edge's run is tried at, each past what blocked the last, before it gives up. */
export const runAttempts = 64

// layout/blocks.ts

/** Block IDs are written in base 36: digits and lowercase letters. */
export const blockIdRadix = 36

// layout/model.ts

/** A card's text height: one line for a file, a kind line and a label for anything else. */
export const cardTextHeight = {file: 36, other: 56}

// layout/placement.ts

/** Room a column gap spares beyond both cards' route clearance (`edgeNodeSpacing`). */
export const columnSpare = 8

// layout/routing/build.ts

/** The narrowest gap between rows of cards that a route turns in. */
export const narrowestTurnGap = 12

// layout/routing/bundles.ts

/** The most rounds of neighbouring swaps that reorder a bundle's runs to cross fewer routes. */
export const bundleSwapRounds = 4
/** A bundle of more runs than this keeps its rule's order: swapping its neighbours would cost too much. */
export const bundleSwapLimit = 16

// layout/routing/clearance.ts

/** How far apart a route is sampled to check it against the cards. */
export const clearanceSampleSpacing = 4
/** Samples a card is tested against together, as one run within its bounds. */
export const clearanceSampleRun = 16

// layout/routing/context.ts

/** How far apart routes are sampled to find their crossings: routes keep a track (10) apart, so this finds every one. */
export const crossingSampleSpacing = 6

// layout/routing/corridor-attempt.ts

/** Where a corridor's `Score` holds its length, the one place compared with slack. */
export const scoreLengthIndex = 4

// layout/routing/corridor.ts

/** The tracks a corridor along another route's lane moves by, nearest first, so neither hides the other. */
export const laneShifts = [1, -1, 2, -2]
/** The most clear corridors tried, shortest first. */
export const corridorCandidates = 8
/** Room a corridor's first jog keeps past its start, beyond a full turn. */
export const jogLead = 8
/** The least crowded turn pairs tried when crowding is all that's left to fix. */
export const crowdedTurnPairs = 6

// layout/routing/runs.ts

/** How near the place it was moved to a run must land to count as moved there. */
export const runPlacement = 0.05

// layout/routing/trunk-moves.ts

/** The most places a trunk is tried at, each half a track or more from one that failed, before it stays put. */
export const trunkMoveAttempts = 6

// layout/routing/trunk-swaps.ts

/** Runs across the layers this near each other are on one course. */
export const sameCourseTolerance = 1.5

// layout/self-loops.ts

/** Room a card's first self-loop reaches past its arrowhead's lead-in before it turns back. */
export const loopLeadIn = 3

// layout/unlinked-columns.ts

/** Passes that settle unlinked cards' columns: each may move a card the last one placed. */
export const columnPasses = 3

// layout/unlinked.ts

/** Each later layer costs this fraction (one over it) of what one more row of cards across the whole layout would add to its area. */
export const layerCostDivisor = 3

// graph-transition/quality.ts

/** Degrees in a half turn, to convert from radians. */
export const halfTurnDegrees = 180
/** A straight run more than this many degrees off both axes is slanted. */
export const slantDegrees = 3

// graph-transition/crossing.ts

/** A move is checked at every fortieth of it: as finely as a scrub shows it. */
export const scrubSteps = 40
/** How far apart a morphed route is sampled to check it against the cards. */
export const morphSampleSpacing = 4
/** How much more, in degrees, a morph may turn than either end does before it is redrawn instead. */
export const turnAllowance = 5
/** How much longer, in layout units, a morph's slanted run may be than either end's before it is redrawn instead. */
export const slantAllowance = 12

// Shared by cards, badges and their measures

/** Card widths are whole multiples of this, so a card's text grows it a step at a time rather than a unit. */
export const cardWidthStep = 4
/** A whole as a percentage, for CSS percentages (a `color-mix` share, a `vh` length). */
export const percent = 100
/** Thousandths: what a stroke's emphasised width and a grid's opacity are rounded to, so they compare and print stably. */
export const thousandths = 1000

// arrowhead.ts

/**
 * An equilateral triangle: its height is √3 / 2 of its side, so its half-base is its height over √3; shrinking it by r
 * on every side shortens its height by `insetHeight` × r.
 */
export const equilateral = {sqrt3: Math.sqrt(3), insetHeight: 3}
/** The side of `arrowheadPath`'s arrowhead, by default. */
export const arrowheadSide = 7

// content-start.ts

/** The CSS px content keeps from a view's edges where it opens, by default (`contentStart`). */
export const contentMargin = 12

// diff-card/lines.ts

/** Characters a changed value's excerpt keeps either side of the change: a `share` (one over it) of its budget, at most `most`. */
export const excerptContext = {most: 12, share: 4}
/** A changed value's excerpt shrinks by this factor until it fits its lines, down to `excerptLeast` characters. */
export const excerptShrink = 0.75
export const excerptLeast = 4

// diff-card/metrics.ts

/**
 * Card geometry in card units: text runs from `textLeft` (`fileTextLeft` on a file card, after its icon) to
 * `textInset` before the card's right side. Advances are at the type scale's default size (12): `textScale` scales them.
 */
export const diffCardMetrics = {
  textLeft: cardTextMetrics.inset,
  textInset: cardTextMetrics.inset,
  fileTextLeft: cardTextMetrics.fileInset,
  /** Advance of one character at the card's text size (12px), rounded up so text never needs more room than reserved. */
  charWidth: cardTextMetrics.monoAdvance,
  firstBaseline: cardTextMetrics.firstBaseline,
  line: 14,
  /** Extra space above the label, and above the field changes. */
  labelGap: 6,
  fieldsGap: 6,
  fieldGap: 2,
  /** Space under the last line, above the footer. */
  bottom: 15,
  fieldLineLimit: 3,
  /** Advance of one character of human text (a kind line in words), narrower than the monospace one. */
  proseCharWidth: cardTextMetrics.proseAdvance,
  /** A field value longer than this many lines is left to the detail panel: the card says so instead of showing part of it. */
  valueLineLimit: 6,
  /** The most lines a changed field value's old and new sides take together (see `changedValueLines`). */
  changedValueLines,
} as const

// edge-arrows/corridor.ts

/** How far apart a corridor route is sampled to check it against the cards it passes. */
export const corridorSampleSpacing = 4

// edge-arrows/paths.ts

/** A quarter circle's cubic handles as a share of its radius, to eight places (`quarterArcHandle` rounds it to four). */
export const preciseArcHandle = 0.55228475

// fit.ts

/** The CSS px a fitted drawing keeps from its stage's sides, by default. */
export const fitPaddingDefault = 16
/** A stage cover's rectangle is four numbers: its x, y, width and height. */
export const coverRectFields = 4
/** The most rounds that raise a fitted drawing's top and bottom clear of the host's covers; each only raises, so they settle within it. */
export const coverSettleRounds = 4

// graph-canvas/badges.ts

/** The widest a badge makes a graph's cards, as a multiple of the card range's most: half again. */
export const badgeWidthGrowth = 1.5

// graph-canvas/edges.ts

/** Entering and leaving cards scale from `from` of their size, growing by `growth` of it as they fade in. */
export const cardEntryScale = {from: 0.9, growth: 0.1}
/**
 * The points at a route's end that follow its target card as it scales: the arrowhead's straight lead-in (its last
 * segment) and the handle before it, so the run stays straight.
 */
export const followedEndPoints = 5

// graph-canvas/view-change.ts

/**
 * When cards and relationships fade in a change of view, as shares of it: leaving cards fade out until `cards`, and
 * arriving ones fade in after it; arriving relationships fade in after `edges`, leaving ones fade out before its mirror.
 */
export const viewChangeFades = {cards: 0.45, edges: 0.6}

// motion.ts

/** Easing polynomials' coefficients: smoothstep t²(3 − 2t), settle t²(6 − 8t + 3t²) and smootherstep t³(t(6t − 15) + 10). */
export const smoothstepTerms = {constant: 3, linear: 2}
export const settleTerms = {constant: 6, linear: 8, square: 3}
export const smootherstepTerms = {square: 6, linear: 15, constant: 10}

// routes/turns.ts

/** Runs turning less than this many degrees in all are the imperceptible bends of a nearly straight stretch (`inflections`). */
export const inflectionDegrees = 3

// summary.ts

/** Room a summary message keeps for its envelope, within the protocol's message limit, in bytes. */
export const summaryEnvelope = 512

// surfaces.ts

/** How far apart a route is sampled to find the cards it crosses: well under a card's height, so one it passes through has samples inside. */
export const crossedSampleSpacing = 8

// svg-status.ts

/**
 * Icon size, gap after an icon, gap between parts of an SVG status line, and the estimated advance of a status
 * word's character at the type scale's default size (12), in user units.
 */
export const svgIcon = 12,
  svgIconGap = 2.5,
  svgPartGap = 10,
  svgWordAdvance = 6.5

// table-controls.ts

/** The most columns a table's sort control offers, and the longest a sort choice's label reads before it is cut short. */
export const sortColumnLimit = 24
export const sortLabelLength = 80

// wrap.ts

/** The exhaustive wrap search runs only on rows a renderer actually wraps: at most this many items, into at most this many lines. */
export const wrapSearchLimits = {items: 40, lines: 6}

// zoom.ts

/** Zoom levels are rounded to a millionth, so stepping back lands exactly. */
export const zoomPrecision = 1e6

// react/components.tsx

/** The most text widths kept measured; past it the cache starts over. */
export const measuredWidthsLimit = 2000
/** A highlighted arrowhead's stroke width, so it reads bolder than its route. */
export const highlightArrowStroke = 5

// react/covered-padding.ts

/** A drawing scaled more than this times its fit scale (past rounding) has been zoomed in, so it scrolls under the host's covers. */
export const zoomedPastFit = 1.001

// react/drag-pan.ts

/** How long after a drag the click that ends it is swallowed, ms: a browser that sends no click lets the next one through. */
export const dragClickMs = 300

// react/fit.ts

/** The least height, CSS px, a fitted stage keeps by default. */
export const fitMinHeight = 200

// react/graph-canvas/anchored-scroll.ts

/** The most passes that settle an anchored drawing where it was: each adds room, which moves a centred drawing only half as far. */
export const anchorPasses = 12

// react/graph-canvas/canvas.tsx and entity-card.tsx

/** The type scale's default size, px: card text is measured at it and scaled by the theme's size over it. */
export const defaultTypeSize = 12
/** Room between a kind line and its expander, on top of the expander's size. */
export const expanderGap = 4

// react/graph-canvas/card-change.tsx

/** How far above a card's bottom its change status sits: centred in its footer band. */
export const footerStatusRaise = 5.5

// react/graph-canvas/card-icon.tsx

/** The size of the grid a card icon's glyph is drawn on (Lucide's 24-unit view box). */
export const iconGrid = 24
/** A card's old icon is drawn until its crossfade to the new one is this far through. */
export const iconCrossfadeEnd = 0.999

// react/graph-canvas/entity-card.tsx

/**
 * A file card's icon path is drawn for a card centred on `centre` (as wide as `cardWidth`): moved by it, less half the
 * card's width, it lands at the card's left. It sits `raise` above its line's baseline.
 */
export const fileIconOffset = {centre: 100, raise: 4}

// react/graph-canvas/facts.tsx

/** A badge's text baseline sits this far below its pill's middle. */
export const badgeTextDrop = 4

// react/graph-canvas/framing.ts

/** The frame of a graph with nothing laid out yet. */
export const emptyFrame = {width: 760, height: 420}
/** How much more a changed card counts than an unchanged one when a scroll chooses which cards to keep in view. */
export const changedCardWeight = 100
/** When the area doesn't fit, the scroll may leave up to this fraction (one over it) of the view as slack. */
export const scrollSlackDivisor = 4

// react/graph-canvas/group-node.tsx

/** A boundary's corner radius, and the baselines of its heading below its top and of its status above its bottom. */
export const groupCornerRadius = 8
export const groupHeadingBaseline = 28
export const groupStatusRaise = 8

// react/icons.tsx

/** The most icons' resolved mask layers kept; past it the cache starts over. */
export const resolvedLayersLimit = 200

// react/layout-components.tsx

/** A fading row's height, in ems at full presence: it shrinks with its presence. */
export const fadingRowEm = 1.5

// react/shell/focus.ts

/** A focused item scrolled into view lands this fraction (one over it) of the way into it. */
export const focusScrollDivisor = 5

// react/shell/selection.ts

/** How far, CSS px, a pointer may move between pressing and releasing and still click rather than drag. */
export const clickSlop = 4

// react/zoom.ts

/** The wheel distance, CSS px, that zooms by a factor of e. */
export const wheelZoomRate = 400
