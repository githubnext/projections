// Sizes, steps and limits of the kit-routing projection, each with what it is for.

/** The renderer packages whose scenarios draw routed relationships, as `tools visual-diff` names their directories. */
export const routedRenderers = ['database', 'dependency-injection', 'gallery', 'github-actions', 'graph']

/**
 * Scenarios too large to draw a hundred times over, as the harness leaves them out of its every-frame specs
 * (`stressScenarios` in packages/renderers/harness/scripts/inspector.mjs).
 */
export const stressScenarios = new Set(['graph/large-workspace'])

/** The frame width scenarios are drawn at, CSS px: `tools visual-diff`'s desktop width. */
export const frameWidth = 1280
/** Viewport height around the frame, CSS px, as `tools visual-diff` draws it. */
export const viewportHeight = 900
/** Room beside the frame, so a frame as wide as the page never brings a scroll bar. */
export const viewportSlack = 40

/** How many steps an animated comparison is sampled in, from progress 0 to 1: 1% steps. */
export const animationSteps = 100
/** The progress at which an animated comparison's labels are read: halfway, where nothing is at either end. */
export const midway = 0.5

/** Spacing of the points a route is sampled at, in layout units, to measure its turns and find its crossings. */
export const sampleSpacing = 2
/**
 * How near another route's course a route's sample lies, in layout units, when the two run together there: two routes
 * sampled each at its own spacing lie a fraction of a unit apart along a run they share, and routes drawn apart keep a
 * track (10 units) apart.
 */
export const sharedRunTolerance = 1
/**
 * The fewest samples in a row within `sharedRunTolerance` of another route that make a run the two share. A single
 * sample that near is where a route crosses or meets the other, which its own samples either side of it measure.
 */
export const sharedRunSamples = 2
/** The cells, in layout units, a route's segments are filed in to find those near a sample of another route. */
export const sharedRunCell = 8
/** A route's course length is rounded to this many layout units, so a sub-pixel shift doesn't read as a change. */
export const lengthStep = 10
/** Opacities are recorded to this many decimal places: enough for edges-continuous's 0.999. */
export const opacityDecimals = 3
/** A turn of the heading smaller than this, in radians, between two samples is noise on a straight run, not a turn. */
export const headingNoise = 0.02
/** A quarter turn, in radians: a route's turns are its total turning in quarter turns. */
export const quarterTurn = Math.PI / 2

/** The Chromium switches `tools visual-diff` draws with, so text is measured as it draws it. */
export const chromiumSwitches = [
  '--disable-gpu',
  '--disable-partial-raster',
  '--disable-lcd-text',
  '--font-render-hinting=none',
  '--force-color-profile=srgb',
]

/** Scenarios drawn at once, each in a page of its own. */
export const workers = 2

/**
 * The edges the kit's scrub suite knows still fade mid-animation, each with why, by scenario and drawn edge key: one
 * list, which this projection's edges-continuous rule reads too, so a fix shrinks both.
 */
export const knownFadesFile = 'packages/renderers/kit/browser/invariants/known-fades.json'
/**
 * The scrub suite's name for the viewport scenarios are drawn at here (`frameWidth`): a known fade that names its
 * viewports applies here only when it names this one.
 */
export const knownFadesViewport = 'desktop'
