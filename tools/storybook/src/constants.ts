// The Storybook's sizes, timings and demo values, each named and documented once (docs/maintainers/linting.md#rules-of-our-own),
// grouped by the module that uses them.

// .storybook/main.ts

/** Vite warns about a chunk past this many kB; the Storybook bundles every renderer, so its chunks are large by design. */
export const chunkSizeWarningKb = 4000

// src/runtime.ts and harness/host/explorer.tsx

/** How long a comparator run may take in the Storybook's rules Worker before it is stopped, ms. */
export const rulesDeadlineMs = 10_000

// src/icon-gallery.tsx

/** The sizes the icon gallery draws each icon at: the text sizes, then one large size. */
export const iconSizes = [14, 16, 24, 64] as const
/** The sizes the icon variants story draws each variant at, CSS px: text sizes, then one large size. */
export const variantSizes = [12, 16, 32] as const
/** The size the icon variants story draws each variant's `SvgIcon` at, CSS px: its largest size. */
export const variantSvgSize = 32
/** An SVG card's status line in the gallery: room past the status's width, the line's height and its baseline. */
export const cardStatusLine = {padding: 16, height: 20, baseline: 14} as const
/**
 * The gallery table's minimum column widths, so a panel's tables line up: the icon's name, each size's column past the
 * size itself, and the card footer, SVG card and summary bar columns.
 */
export const galleryColumns = {icon: 128, sizePadding: 28, cardFooter: 168, svgCard: 168, summaryBar: 200} as const

// harness/host/core.tsx

/** The custom host page's width, heading size and filled stage's height, and the stand-in utility bar's size, CSS px. */
export const customHost = {maxWidth: 1100, headingSize: 20, fillHeight: 520} as const
export const utilityStandIn = {width: 320, height: 40} as const

// harness/host/embed.tsx

/** The scoped-embed page's spacing, heading size, slider start, select width and scroll area height, CSS px. */
export const embedPage = {space: 16, headingSize: 18, sliderStart: 40, selectWidth: 192, scrollHeight: 96} as const
/** A slider's range, from 0, as a percentage. */
export const sliderMax = 100

// harness/host/explorer.tsx

/** The demo caption's title and subtitle sizes, CSS px, and the subtitle's opacity. */
export const demoCaption = {titleSize: 14, subtitleSize: 12, subtitleOpacity: 0.75} as const

// harness/host/fit-plan.tsx

/**
 * The fit-plan page: its padding, the bar's width and gap, each button's width, and the flexible spacer's least width in
 * the wide plan and the narrow one, CSS px.
 */
export const fitPlanPage = {padding: 16, width: 800, gap: 8, button: 80, wideSpacer: 400, narrowSpacer: 100} as const

// harness/host/params.ts

/** A Git commit's full hex length, and a SHA-256 digest's, for synthetic revisions and digests. */
export const commitHexLength = 40
export const sha256HexLength = 64
/** The explorer's padding on each side (`.demo .ph-explorer`). */
export const explorerPadding = 16

// harness/host/tour.tsx

/** The tour's divider starts halfway; its buttons seek to a quarter, and move the divider to 30%. */
export const tourStart = {swipe: 0.5} as const
export const tourSeek = {progress: 0.25, swipe: 0.3} as const
/** A progress or divider position is shown as a percentage of this whole. */
export const percentWhole = 100
