// The VS Code host's constants: named thresholds, limits, timings and theme ratios (docs/maintainers/linting.md#rules-of-our-own),
// grouped by the module that uses them.

/** What a fraction (a progress, a share) is multiplied by to read as a percentage. */
export const percentScale = 100

// about.tsx

/** A comparator digest as the About text shows it: `sha256:` and the first twelve hex digits of the hash. */
export const shortDigestLength = 19

// controls.tsx

/** At most this many choices a choice control shows as segmented buttons; more take a select. */
export const segmentedChoicesMax = 4
/** The slowest playback speed the speed select offers: half speed. */
export const slowestSpeed = 0.5

// detail-card/value-change.tsx, varied.tsx

/** The longest value text shown whole; a longer one is cut to `shortValueKept` characters and an ellipsis. */
export const shortValueLength = 160
/** The characters a value text cut short keeps before its ellipsis. */
export const shortValueKept = 157

// loading.tsx

/** How long, ms, a load may take before its loading indicator shows, so a fast load never flashes it. */
export const loadingDelay = 300

// theme/tokens.ts

/** The largest value an RGB channel has: white's. */
export const channelMax = 255
/** The contrast text keeps against the surfaces it sits on: WCAG's AA minimum for body text. */
export const textContrast = 4.5
/** The contrast text keeps in a high contrast theme: WCAG's AAA minimum. */
export const highContrastText = 7
/** The contrast edges and subtle text keep: WCAG's minimum for non-text interface components. */
export const edgeContrast = 3
/** Below this contrast with the surface under it, a theme's surface isn't a visible step, and one is mixed in. */
export const surfaceStepContrast = 1.06
/**
 * How far a raised surface, and an inset one, is mixed when the theme draws no visible step: a raised one toward the
 * text, an inset one toward the text in a light theme and toward black in a dark one.
 */
export const raisedStepMix = 0.04
/** How far a header surface is mixed toward the text from the raised surface when the theme draws no visible step. */
export const headerStepMix = 0.06
/** How many times a fill is made more translucent before it is kept as it is. */
export const fillFadeTries = 20
/** How much of its opacity a fill too strong for the text over it keeps at each try. */
export const fillFade = 0.8
/** How far a border the theme doesn't draw is mixed from the background toward the text. */
export const borderMix = 0.15
/** The opacity of a muted border. */
export const mutedBorderAlpha = 0.7
/** The opacity of the accent's muted fill, and of its highlight. */
export const accentMutedAlpha = 0.15
export const accentHighlightAlpha = 0.25
/** The opacity of a change hue's muted fill and of its highlight, in other themes and in high contrast ones. */
export const hueMutedAlpha = {regular: 0.15, highContrast: 0.12} as const
export const hueHighlightAlpha = {regular: 0.3, highContrast: 0.2} as const
/** The opacity of a medium shadow the theme doesn't set, in dark and light themes. */
export const shadowAlpha = {dark: 0.36, light: 0.16} as const

// views/table.tsx

/** How many rows the table view shows at once. */
export const tablePageSize = 100

// views/text.tsx

/** How far below a step boundary a progress still counts as the step before it, so floating-point error lands it in its own step. */
export const textStepEpsilon = 1e-9
