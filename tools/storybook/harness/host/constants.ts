// The harness host's sizes, timings and fixture shapes, each named and documented once
// (docs/maintainers/linting.md#rules-of-our-own).

/** The explorer's padding on each side (`.demo .ph-explorer`). */
export const explorerPadding = 16
/** How long a comparator check or run may take in the harness, ms. */
export const rulesDeadlineMs = 10_000
/** A host caption's title and detail sizes, px, and how faint its detail is. */
export const captionText = {title: 14, detail: 12, detailOpacity: 0.75}

/** The stand-in bar `?utility` floats in the stage's utility area, px. */
export const utilityStandIn = {width: 320, height: 40}
/** The custom host's page: its widest, its heading's size, and the height its filled view takes, px. */
export const customHostPage = {maxWidth: 1100, heading: 20, fillHeight: 520}

/** The embedded surface's spacing and heading size, px, and its controls' sizes: a slider's value of its range, a select's width, a scroll area's height. */
export const embedSurface = {gap: 16, padding: 16, heading: 18}
export const embedControls = {sliderValue: 40, sliderMax: 100, selectWidth: 192, scrollHeight: 96}

/** The planned bar's page: padding, the sized width the bar lays out in, its gap and its buttons' width, px. */
export const fitPlanPage = {padding: 16, width: 800, gap: 8, buttonWidth: 80}
/** The least room the bar's spacer keeps, px, by plan: wide plans leave room for the zoom control. */
export const fitPlanSpacer = {wide: 400, narrow: 100}

/** Hex digits in a Git commit ID and in a SHA-256 digest. */
export const commitLength = 40
export const sha256Length = 64

/** The tour's divider at start, the progress and divider its buttons seek to, and percent for its readouts. */
export const tourStart = {swipe: 0.5}
export const tourSeek = {progress: 0.25, swipe: 0.3}
export const percent = 100
