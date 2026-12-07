// Text of several lines set against the edge of the change region holding it (probe call `insets`).
import type {FlushText} from '../types.js'
import {fontMetrics} from './font-metrics.js'
import {colorAlpha, describe, px, visible, visuallyHidden} from './paint.js'

/**
 * The least room, in CSS px, between a region's edge and the line boxes of text of several lines inside it: above and
 * below, and before its lines, where a block of text reads as set in from the tint (a card's own inset is more).
 */
export const regionInset = {block: 2, inline: 4}

/** How far an outline's offset may sit short of its width and still count as drawn inside its box: float noise. */
const offsetSlop = 0.01
/** How far a line's box may reach past its region's and still count as inside it: a client rect's rounding. */
const rectSlop = 0.5
/** How far short of `regionInset` a gap may fall and still pass: half a device pixel's antialiasing at 2x. */
const insetSlop = 0.25

const transparent = (color: string) => colorAlpha(color) <= 0.01

/** Whether a box paints a surface of its own: a background color or image. */
const paints = (style: CSSStyleDeclaration) => !transparent(style.backgroundColor) || style.backgroundImage !== 'none'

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

/**
 * Whether an element is a label: its text box trimmed to its capitals (`text-box`, the kit's `pk-label`) around words
 * alone, centred in its box by its own padding, which the label-centring check measures. A trimmed box holding blocks
 * (a stack of lines) centres none of them.
 */
function label(element: Element): boolean {
  const trim = getComputedStyle(element).getPropertyValue('text-box-trim')
  return trim !== '' && trim !== 'none' && ![...element.children].some(child => !getComputedStyle(child).display.startsWith('inline'))
}

/**
 * The text a region draws on its own tint: in no region inside it, on no surface of its own there (a status band, a
 * pill) and in no label, shown, and not visually hidden.
 */
function ownText(region: Element): Text[] {
  const texts: Text[] = []
  const walker = document.createTreeWalker(region, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!(node instanceof Text) || !node.data.trim() || !parent) continue
    let inner: Element | null = parent
    while (inner && inner !== region && !inner.hasAttribute('data-change') && !paints(getComputedStyle(inner)) && !label(inner)) {
      inner = inner.parentElement
    }
    if (inner !== region) continue
    const style = getComputedStyle(parent)
    if (style.visibility === 'hidden' || visuallyHidden(parent, style) || !visible(parent)) continue
    texts.push(node)
  }
  return texts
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

/** The line boxes a text node's words are drawn on, each with its baseline: its top less its font's ascent. */
function lineBoxes(node: Text): LineBox[] {
  const range = document.createRange()
  range.setStart(node, node.data.search(/\S/u))
  range.setEnd(node, node.data.trimEnd().length)
  const holder = node.parentElement
  const ascent = holder ? fontMetrics(getComputedStyle(holder)).ascent * drawnScale(holder) : 0
  return [...range.getClientRects()]
    .filter(rect => rect.width > 0 && rect.height > 0)
    .map(rect => ({top: rect.top, bottom: rect.bottom, left: rect.left, baseline: rect.top + ascent}))
}

/**
 * Change regions (an element marked `data-change`, filled and edged all round, as the kit's `pk-region`) whose text
 * runs to several lines yet starts or ends within `regionInset` px of the region's edge, above, below or before it:
 * a row padded for one line holding a stack of lines, its first pressed against the tint's edge. Text on one line, a
 * row's label centred in its height, is not checked; nor is the end of a line, which an ellipsis may cut, nor an
 * inline-level region (a chip or pill wrapping in its line).
 */
export function flushText(root: Element = document.body): FlushText[] {
  const regions = new Map<Element, {top: number; bottom: number; left: number}>()
  for (const element of root.querySelectorAll('[data-change]')) {
    const edges = regionOf(element)
    if (edges && visible(element)) regions.set(element, edges)
  }
  const found: FlushText[] = []
  for (const [region, edges] of regions) {
    const box = region.getBoundingClientRect()
    // Lines inside its box: text drawn past it (a tab hanging off it, a label trimmed to its capitals) is another
    // check's.
    const lines = ownText(region)
      .flatMap(lineBoxes)
      .filter(line => line.top >= box.top - rectSlop && line.bottom <= box.bottom + rectSlop && line.left >= box.left - rectSlop)
    const scale = drawnScale(region)
    if (lineCount(lines, scale) < 2) continue
    // In the region's own CSS px, however a renderer scales its drawing to fit.
    const gaps = {
      top: (Math.min(...lines.map(line => line.top)) - box.top) / scale - edges.top,
      bottom: (box.bottom - Math.max(...lines.map(line => line.bottom))) / scale - edges.bottom,
      left: (Math.min(...lines.map(line => line.left)) - box.left) / scale - edges.left,
    }
    const short: FlushText[] = []
    if (gaps.top < regionInset.block - insetSlop) short.push({element: describe(region), side: 'top', gap: gaps.top})
    if (gaps.bottom < regionInset.block - insetSlop) short.push({element: describe(region), side: 'bottom', gap: gaps.bottom})
    if (gaps.left < regionInset.inline - insetSlop) short.push({element: describe(region), side: 'left', gap: gaps.left})
    const [least] = short.toSorted((a, b) => a.gap - b.gap)
    if (least) found.push({...least, gap: Math.round(least.gap * 10) / 10})
  }
  return found
}
