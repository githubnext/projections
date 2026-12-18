// The width a summary bar takes with every figure on one line, for a box that hugs its content (a snapshot's card).

/** A computed length, CSS px: 0 when unset. */
const px = (value: string | undefined) => Number.parseFloat(value ?? '') || 0

/** Whether `item`'s words may wrap (`data-summary-wraps`: a static medium's figures, and what the Changes scope hides). */
const mayWrap = (item: HTMLElement) => item.matches('[data-summary-wraps]')

/** The inline styles `widthsAt` overrides, to put back. */
const pick = ({width, flexShrink, flexWrap}: CSSStyleDeclaration) => ({width, flexShrink, flexWrap})

/**
 * The widths, CSS px, of `items`, those whose words may wrap at the CSS width `width` on one row (unshrunk, their
 * change counts beside their words) and the rest as they are: every override is set before any box is read, so the
 * page lays out once, and then put back.
 */
function widthsAt(items: readonly HTMLElement[], width: 'min-content' | 'max-content'): number[] {
  const wrapping = items.filter(mayWrap).map(item => ({item, style: pick(item.style)}))
  for (const {item} of wrapping) Object.assign(item.style, {width, flexShrink: '0', flexWrap: 'nowrap'})
  const measured = items.map(item => item.getBoundingClientRect().width)
  for (const {item, style} of wrapping) Object.assign(item.style, style)
  return measured
}

/** The sum of `widths`, CSS px, each with `gap` after it. */
const sum = (widths: readonly number[], gap = 0) => widths.reduce((total, width) => total + width + gap, 0)

/** The widest of `widths`, CSS px, or 0. */
const widest = (widths: readonly number[]) => widths.reduce((most, width) => Math.max(most, width), 0)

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
  // The measuring row lays every figure out on one line, as wide as its words.
  const figures = sum(
    [...bar.querySelectorAll<HTMLElement>('[data-summary-measure] [data-summary-figure]')].map(item => item.getBoundingClientRect().width),
  )
  const presence = bar.querySelector<HTMLElement>('[data-summary-presence]')
  const lead = presence ? presence.scrollWidth : 0
  const trail = bar.querySelector<HTMLElement>('[data-summary-trail]')
  const trailStyle = trail ? bar.ownerDocument.defaultView?.getComputedStyle(trail) : undefined
  const fixed = trail ? sum(widthsAt([...trail.querySelectorAll<HTMLElement>('[data-summary-fixed]')], 'max-content'), gap) : 0
  const end = fixed > 0 ? fixed + px(trailStyle?.paddingLeft) + px(trailStyle?.paddingRight) : 0
  const sides = px(style?.paddingLeft) + px(style?.paddingRight) + px(style?.borderLeftWidth) + px(style?.borderRightWidth)
  // The lead spacer, the figures and the trail sit in a row, two gaps apart.
  return Math.ceil(figures + lead + 2 * gap + 2 * end + sides)
}

/**
 * The least width, CSS px, the summary bar `bar` takes when it wraps (`SummaryBar`'s `wrap`): its widest figure, or of
 * its fixed content at its end (a figure that wraps its own words, as a static medium's do, at its longest word), plus
 * the bar's padding and borders. A narrower box would cut that figure off, or break its longest word.
 */
export function summaryBarLeast(bar: HTMLElement): number {
  const view = bar.ownerDocument.defaultView
  const style = view?.getComputedStyle(bar)
  const figures = [...bar.querySelectorAll<HTMLElement>('[data-summary-measure] [data-summary-figure]')]
  const trail = bar.querySelector<HTMLElement>('[data-summary-trail]')
  const trailStyle = trail ? view?.getComputedStyle(trail) : undefined
  // The fixed content sits in the trail, with the trail's own padding around it.
  const fixed = trail ? [...trail.querySelectorAll<HTMLElement>('[data-summary-fixed]')] : []
  const fixedWidest = widest(widthsAt(fixed, 'min-content'))
  const trailRoom = fixedWidest > 0 ? px(trailStyle?.paddingLeft) + px(trailStyle?.paddingRight) : 0
  const least = Math.max(widest(widthsAt(figures, 'min-content')), fixedWidest + trailRoom)
  const sides = px(style?.paddingLeft) + px(style?.paddingRight) + px(style?.borderLeftWidth) + px(style?.borderRightWidth)
  return Math.ceil(least + sides)
}
