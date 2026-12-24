// Text of several lines set against the edge of the change region holding it (probe call `insets`).
import type {FlushText} from '../types.js'
import {fontMetrics} from './font-metrics.js'
import {describe, px, visible} from './paint.js'
import {acrossBand, bandsIn, paints, transparent} from './bands.js'
import {ownText} from './own-text.js'
import {clippedAway} from './clipped.js'
import {insetSlop, offsetSlop, rectSlop, regionInset, roughPxQuoteScale} from '../constants.js'
import {offSystem} from './off-system.js'
export {regionInset} from '../constants.js'

/** The color a shadow is drawn in: its color function or keyword, `currentColor` when it names none. */
const shadowColor = (shadow: string) =>
  /(?:rgba?|color|hsla?|oklch|oklab|lab|lch)\([^)]*\)|\btransparent\b/u.exec(shadow)?.[0] ?? 'currentColor'

/**
 * How wide a region's edge is on each side, unscaled: its border, else a visible sharp inset shadow spread all round,
 * else a visible outline drawn inside its box.
 */
function edgeWidths(style: CSSStyleDeclaration): {top: number; bottom: number; left: number} | undefined {
  const border = (side: string) =>
    style.getPropertyValue(`border-${side}-style`) !== 'none' && !transparent(style.getPropertyValue(`border-${side}-color`))
      ? px(style.getPropertyValue(`border-${side}-width`))
      : 0
  const spread = Math.max(
    0,
    ...(style.boxShadow === 'none' ? [] : style.boxShadow.split(/,(?![^(]*\))/u))
      .filter(shadow => /\binset\b/u.test(shadow) && (shadowColor(shadow) === 'currentColor' || !transparent(shadowColor(shadow))))
      .map(shadow => {
        const [x = 0, y = 0, blur = 0, size = 0] = shadow
          .replace(shadowColor(shadow), '')
          .split(/\s+/u)
          .filter(part => /^-?[\d.]+px$/u.test(part))
          .map(px)
        return x === 0 && y === 0 && blur === 0 ? size : 0
      }),
  )
  // An outline drawn wholly inside its box (offset in by at least its width, as a removed run's dashes are) reaches as
  // far in as its offset.
  const outline =
    style.outlineStyle !== 'none' && !transparent(style.outlineColor) && px(style.outlineOffset) <= -px(style.outlineWidth) + offsetSlop
      ? -px(style.outlineOffset)
      : 0
  const edge = (side: string) => border(side) || spread || outline
  const widths = {top: edge('top'), bottom: edge('bottom'), left: edge('left')}
  // Edged all round: its right edge too, though the gap before it isn't measured (an ellipsis may cut a line there).
  return widths.top > 0 && widths.bottom > 0 && widths.left > 0 && edge('right') > 0 ? widths : undefined
}

/**
 * How much an element is drawn scaled from its layout (a renderer that fits its drawing with a transform): its drawn
 * height over its laid-out height, 1 when it has none.
 */
function drawnScale(element: Element): number {
  const laidOut = element instanceof HTMLElement ? element.offsetHeight : 0
  return laidOut > 0 ? element.getBoundingClientRect().height / laidOut : 1
}

/** Whether an element is a change region drawn as one: marked changed, filled with a tint and edged all round. */
function regionOf(element: Element): {top: number; bottom: number; left: number} | undefined {
  if (!element.hasAttribute('data-change') || element instanceof SVGElement) return undefined
  const style = getComputedStyle(element)
  // Inline-level boxes (a chip, a pill) are set in their line, as words are: a row or a cell is a block.
  if (style.display.startsWith('inline') || !paints(style)) return undefined
  return edgeWidths(style)
}

/** A line box a text's words are drawn on, with the baseline they stand on. */
interface LineBox {
  top: number
  bottom: number
  left: number
  baseline: number
}

/** How far apart, in px, two baselines may be and still be one line's: rounding, never a line's spacing. */
const baselineSlop = 2

/**
 * How many lines boxes stand on, by their baselines: boxes on one baseline share a line, as runs of different sizes
 * and fonts on one line do, and lines set tighter than their font, whose boxes overlap, stand on lines of their own.
 */
function lineCount(boxes: readonly LineBox[], scale: number): number {
  let lines = 0
  let baseline = Number.NEGATIVE_INFINITY
  for (const box of boxes.toSorted((a, b) => a.baseline - b.baseline)) {
    // In the region's own CSS px, however a renderer scales its drawing to fit.
    if ((box.baseline - baseline) / scale > baselineSlop) {
      lines += 1
      baseline = box.baseline
    }
  }
  return lines
}

/**
 * The line boxes a text node's words are drawn on in `region`, each with its baseline: its top less its font's ascent.
 */
function lineBoxes(node: Text, region: Element): LineBox[] {
  const range = document.createRange()
  range.setStart(node, node.data.search(/\S/u))
  range.setEnd(node, node.data.trimEnd().length)
  const holder = node.parentElement
  const ascent = holder ? fontMetrics(getComputedStyle(holder)).ascent * drawnScale(holder) : 0
  // Lines a box inside the region clips away (a clamped heading's lines past its limit) aren't drawn.
  return [...range.getClientRects()]
    .filter(rect => rect.width > 0 && rect.height > 0 && !clippedAway(rect, holder, region))
    .map(rect => ({top: rect.top, bottom: rect.bottom, left: rect.left, baseline: rect.top + ascent}))
}

/**
 * Change regions (an element marked `data-change`, filled and edged all round, as the kit's `pk-region`) whose text
 * runs to several lines yet starts or ends within `regionInset` px of the region's edge, above, below or before it:
 * a row padded for one line holding a stack of lines, its first pressed against the tint's edge. Rows and bands edged
 * above and below (`bandOf`: a table's header and rows) are measured the same way at their top and bottom, so a heading
 * wrapped onto three lines can't touch the header's lines. Text on one line, a row's label centred in its height, is
 * not checked; nor is the end of a line, which an ellipsis may cut, nor an inline-level region (a chip or pill wrapping
 * in its line), nor a region in a subtree marked off the design system (`offSystem`), nor text in one inside a region.
 */
export function flushText(root: Element = document.body): FlushText[] {
  const regions = new Map<Element, {top: number; bottom: number; left?: number; band?: true}>()
  const exempt = offSystem(root)
  for (const element of root.querySelectorAll('[data-change]')) {
    const edges = regionOf(element)
    if (edges && !exempt(element) && visible(element)) regions.set(element, edges)
  }
  for (const [element, edges] of bandsIn(root)) {
    if (!regions.has(element) && !exempt(element)) regions.set(element, {...edges, band: true})
  }
  const found: FlushText[] = []
  for (const [region, edges] of regions) {
    const box = region.getBoundingClientRect()
    // A region's lines inside its box: text drawn past it (a tab hanging off it, a label trimmed to its capitals) is
    // another check's. A band's lines across its edge too: text over its line is what this measures.
    const inside = (line: LineBox) =>
      edges.band === true
        ? acrossBand(line, box)
        : line.top >= box.top - rectSlop && line.bottom <= box.bottom + rectSlop && line.left >= box.left - rectSlop
    const lines = ownText(region, edges.band === true)
      .filter(node => !exempt(node))
      .flatMap(node => lineBoxes(node, region))
      .filter(inside)
    const scale = drawnScale(region)
    if (lineCount(lines, scale) < 2) continue
    // In the region's own CSS px, however a renderer scales its drawing to fit.
    const gaps = {
      top: (Math.min(...lines.map(line => line.top)) - box.top) / scale - edges.top,
      bottom: (box.bottom - Math.max(...lines.map(line => line.bottom))) / scale - edges.bottom,
      left:
        edges.left === undefined ? Number.POSITIVE_INFINITY : (Math.min(...lines.map(line => line.left)) - box.left) / scale - edges.left,
    }
    const short: FlushText[] = []
    if (gaps.top < regionInset.block - insetSlop) short.push({element: describe(region), side: 'top', gap: gaps.top})
    if (gaps.bottom < regionInset.block - insetSlop) short.push({element: describe(region), side: 'bottom', gap: gaps.bottom})
    if (gaps.left < regionInset.inline - insetSlop) short.push({element: describe(region), side: 'left', gap: gaps.left})
    const [least] = short.toSorted((a, b) => a.gap - b.gap)
    if (least) found.push({...least, gap: Math.round(least.gap * roughPxQuoteScale) / roughPxQuoteScale})
  }
  return found
}
