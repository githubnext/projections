// Storybook's sizes and timings, each named and documented once (docs/maintainers/linting.md#rules-of-our-own).

/** How long a comparator check or run may take in Storybook, ms. */
export const rulesDeadlineMs = 10_000
/** The icon gallery's sizes: text sizes, then one large size, px. */
export const iconSizes = [14, 16, 24, 64] as const
/** An SVG card's status line in the gallery: room beside its text, its height and its baseline, px. */
export const cardStatus = {room: 16, height: 20, baseline: 14}
/** The gallery table's least column widths, px: the icon's name, room beside each size, the card footer, the SVG card and the summary bar. */
export const galleryColumns = {icon: 128, sizeRoom: 28, cardFooter: 168, svgCard: 168, summaryBar: 200}
