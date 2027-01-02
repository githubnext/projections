// HTML text cut short where it had room to wrap (`textCuts`): with CSS, or by a renderer's script.
import type {TextCut} from '../../types.js'
import {describe, visible} from '../paint.js'
import {textNodes} from '../text-breaks.js'
import {overflowSlack, titleLines} from '../../constants.js'
import {
  breakOpportunities,
  changedValueAttribute,
  couldWrap,
  cutMark,
  densityCut,
  oneLine,
  opaqueHash,
  punctuationBreaks,
} from './shared.js'

let measuring: CanvasRenderingContext2D | null | undefined

/** `style`'s font as a canvas takes it: only the parts its `font` accepts, since one it doesn't drops the whole value. */
const canvasFont = (style: CSSStyleDeclaration) => `${style.fontStyle} ${style.fontWeight} ${style.fontSize} ${style.fontFamily}`

/**
 * The width the first `length` characters of `element`'s text take on one line, in its layout's CSS px: each text node
 * measured in its own font off the page. A range over the text won't do: WebKit draws a range over text cut with an
 * ellipsis only up to the ellipsis, so a first word wider than the box would read as fitting it, and a range is drawn
 * scaled with any transform (a stage zoom).
 */
function prefixWidth(element: Element, length: number): number {
  measuring ??= document.createElement('canvas').getContext('2d')
  if (!measuring) return 0
  let left = length
  let width = 0
  for (const node of textNodes(element)) {
    if (left <= 0) break
    const part = node.data.slice(0, left)
    left -= part.length
    const style = getComputedStyle(node.parentElement ?? element)
    measuring.font = canvasFont(style)
    width += measuring.measureText(part).width + (Number.parseFloat(style.letterSpacing) || 0) * part.length
  }
  return width
}

/**
 * HTML boxes that cut their text with a CSS ellipsis (`text-overflow: ellipsis` on one line) and overflow, whose text
 * has a break opportunity whose first line fits the box: wrapped, it would show whole on more lines instead. In a
 * changed value (`data-projections-changed-value`), any such cut of text that could break, at a break opportunity or
 * at its punctuation (`punctuationBreaks`), even one word: what it hides may be what changed (forem trial
 * F-4aa6cb580260). Only a run of letters or digits with nowhere to break, a hash cut at its stable start (the hash rule)
 * and a density cut (`densityCut`) are passed by there.
 */
export function htmlCuts(root: Element): TextCut[] {
  const found: TextCut[] = []
  for (const element of root.querySelectorAll<HTMLElement>('*')) {
    if (element.closest('svg')) continue
    const style = getComputedStyle(element)
    if (style.textOverflow !== 'ellipsis' || !['nowrap', 'pre'].includes(style.whiteSpace)) continue
    if (element.scrollWidth <= element.clientWidth + overflowSlack) continue
    if (element.closest(oneLine) || !visible(element)) continue
    const text = textNodes(element)
      .map(node => node.data)
      .join('')
    if (densityCut(element, text)) continue
    const where = describe(element.closest('[data-entity-id]') ?? element)
    if (element.closest(`[${changedValueAttribute}]`)) {
      // A hash may be cut at its stable start (the hash rule), though digits in it read as punctuation breaks; a break
      // opportunity around it still counts.
      const punctuated = !opaqueHash(text) && punctuationBreaks(text.trim()).length > 0
      if (breakOpportunities(text).length > 0 || punctuated) found.push({element: where, text: text.trim(), lines: 1, changed: true})
      continue
    }
    const room = element.clientWidth - Number.parseFloat(style.paddingLeft) - Number.parseFloat(style.paddingRight)
    const first = breakOpportunities(text)[0]
    if (first === undefined || prefixWidth(element, first) > room + overflowSlack) continue
    found.push({element: where, text: text.trim(), lines: 1})
  }
  return found
}

/** How many lines `element`'s text takes as drawn. */
function htmlLines(element: Element, range: Range): number {
  range.selectNodeContents(element)
  return new Set([...range.getClientRects()].filter(box => box.width > 0).map(box => Math.round(box.top))).size
}

/**
 * HTML text a renderer cut itself (a literal ellipsis against its text, as `cutAtBreak` or a start cut leaves it) on
 * fewer than `titleLines` lines, whose shown part could break onto another: the element holding the cut text, read
 * once each. For the kit's `BreakableText`, read the whole value across its nested spans.
 */
export function scriptCuts(root: Element): TextCut[] {
  const found: TextCut[] = []
  const seen = new Set<Element>()
  const range = document.createRange()
  for (const node of textNodes(root)) {
    const parent = node.parentElement
    if (!parent || !cutMark.test(node.data) || parent.closest('svg') || parent.closest(oneLine)) continue
    const breakable = parent.closest('.pk-breakable')
    const element = breakable && root.contains(breakable) ? breakable : parent
    if (seen.has(element) || !visible(parent)) continue
    seen.add(element)
    const shown = textNodes(element)
      .map(text => text.data)
      .join('')
    if (!couldWrap(shown) || densityCut(parent, shown)) continue
    const lines = htmlLines(element, range)
    if (lines >= titleLines) continue
    found.push({element: describe(element.closest('[data-entity-id]') ?? element), text: shown.trim(), lines})
  }
  return found
}
