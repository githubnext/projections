// The width a summary bar takes with every figure on one line, for a box that hugs its content (a snapshot's card).

/** A computed length, CSS px: 0 when unset. */
const px = (value: string | undefined) => Number.parseFloat(value ?? '') || 0

/** The summed widths, CSS px, of `elements`, each with `gap` after it. */
const widths = (elements: Iterable<HTMLElement>, gap = 0) =>
  [...elements].reduce((sum, element) => sum + element.getBoundingClientRect().width + gap, 0)

/**
 * The width, CSS px, the summary bar `bar` (a `SummaryBar`'s `[data-summary-bar]`) takes with every figure on one line,
 * nothing behind its "…", as it lays its figures out (see `useSummaryFit`): the figures at their full widths (from its
 * measuring row) and the presence lead whole, centred between the lead spacer and the trail, which keeps the room its
 * fixed content takes free at the start too, plus the bar's padding and borders. A box that hugs its content gives
 * the bar at least this; a narrower one wraps it (`SummaryBar`'s `wrap`) or moves figures into the "…".
 */
export function summaryBarWidth(bar: HTMLElement): number {
  const style = bar.ownerDocument.defaultView?.getComputedStyle(bar)
  const gap = px(style?.columnGap)
  const figures = widths(bar.querySelectorAll<HTMLElement>('[data-summary-measure] [data-summary-figure]'))
  const presence = bar.querySelector<HTMLElement>('[data-summary-presence]')
  const lead = presence ? presence.scrollWidth : 0
  const trail = bar.querySelector<HTMLElement>('[data-summary-trail]')
  const trailStyle = trail ? bar.ownerDocument.defaultView?.getComputedStyle(trail) : undefined
  const fixed = trail ? widths(trail.querySelectorAll<HTMLElement>('[data-summary-fixed]'), gap) : 0
  const end = fixed > 0 ? fixed + px(trailStyle?.paddingLeft) + px(trailStyle?.paddingRight) : 0
  const sides = px(style?.paddingLeft) + px(style?.paddingRight) + px(style?.borderLeftWidth) + px(style?.borderRightWidth)
  // The lead spacer, the figures and the trail sit in a row, two gaps apart.
  return Math.ceil(figures + lead + 2 * gap + 2 * end + sides)
}

/** The least width, CSS px, `item` takes when its words may wrap (`data-summary-wraps`): its longest word's. */
function wrappedWidth(item: HTMLElement): number {
  const was = item.style.width
  item.style.width = 'min-content'
  const width = item.getBoundingClientRect().width
  item.style.width = was
  return width
}

/** The least width, CSS px, of a summary figure: its own, or its longest word's when its words may wrap. */
const figureLeast = (item: HTMLElement) => (item.matches('[data-summary-wraps]') ? wrappedWidth(item) : item.getBoundingClientRect().width)

/**
 * The least width, CSS px, the summary bar `bar` takes when it wraps (`SummaryBar`'s `wrap`): its widest figure (a
 * figure that wraps its own words, at its longest word), or of its fixed content at its end, plus the bar's padding and
 * borders. A narrower box would cut that figure off.
 */
export function summaryBarLeast(bar: HTMLElement): number {
  const view = bar.ownerDocument.defaultView
  const style = view?.getComputedStyle(bar)
  const figures = [...bar.querySelectorAll<HTMLElement>('[data-summary-measure] [data-summary-figure]')]
  const trail = bar.querySelector<HTMLElement>('[data-summary-trail]')
  const trailStyle = trail ? view?.getComputedStyle(trail) : undefined
  // The fixed content sits in the trail, with the trail's own padding around it.
  const fixed = trail ? [...trail.querySelectorAll<HTMLElement>('[data-summary-fixed]')] : []
  const widestOf = (items: HTMLElement[]) => items.reduce((most, item) => Math.max(most, item.getBoundingClientRect().width), 0)
  const fixedWidest = widestOf(fixed)
  const trailRoom = fixedWidest > 0 ? px(trailStyle?.paddingLeft) + px(trailStyle?.paddingRight) : 0
  const widest = Math.max(
    figures.reduce((most, item) => Math.max(most, figureLeast(item)), 0),
    fixedWidest + trailRoom,
  )
  const sides = px(style?.paddingLeft) + px(style?.paddingRight) + px(style?.borderLeftWidth) + px(style?.borderRightWidth)
  return Math.ceil(widest + sides)
}
