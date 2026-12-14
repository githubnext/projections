// Content past its bounds: a document wider than its viewport, elements that cut off their own content, and text cut
// or spilling out of its box.
import type {OverflowMeasurement} from '../types.js'
import {visuallyHidden, visible, describe} from './paint.js'
import {cutText} from './text-bounds.js'
import {clippedReported, overflowOffenders, quotedWords} from '../constants.js'

/** The smallest font size an element's text is set in: of each element holding a run of its text, itself included. */
function textSize(element: HTMLElement): number {
  let size = Number.POSITIVE_INFINITY
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.textContent?.trim() || !node.parentElement) continue
    size = Math.min(size, Number.parseFloat(getComputedStyle(node.parentElement).fontSize))
  }
  return Number.isFinite(size) ? size : Number.parseFloat(getComputedStyle(element).fontSize)
}

/** How far the document extends past its viewport, and the outermost elements that do. */
export function horizontalOverflow(): OverflowMeasurement {
  const root = document.documentElement
  const width = root.clientWidth
  const offenders: Element[] = []
  const clipped = (element: Element) => {
    for (let node = element.parentElement; node && node !== root && node !== document.body; node = node.parentElement) {
      if (['auto', 'scroll', 'hidden', 'clip'].includes(getComputedStyle(node).overflowX)) return true
    }
    return false
  }
  for (const element of document.body.querySelectorAll('*')) {
    if (offenders.length >= overflowOffenders) break
    if (offenders.some(offender => offender.contains(element))) continue
    const box = element.getBoundingClientRect()
    if (box.right > width + 1 && box.width > 0 && !clipped(element) && visible(element)) offenders.push(element)
  }
  return {scrollWidth: Math.max(root.scrollWidth, document.body.scrollWidth), clientWidth: width, offenders: offenders.map(describe)}
}

/**
 * Elements that cut off their own content: `overflow` hidden or clip on an
 * axis, or an inset `clip-path` (as `Group` clips to its outer edge), with
 * more content than fits on it, for example a row collapsed to a
 * zero-height track or text pushed past a fixed box. Scroll containers, text
 * truncated with an ellipsis or a line clamp, and visually hidden content
 * (`sr-only`) are deliberate and don't count, but text in a box less than half
 * its height (an ellipsis box with no line height) is hidden, not truncated. Text cut or spilling out of its
 * box (`cutText`) is reported too.
 */
export function clippedContent(root: Element = document.body): string[] {
  const found: string[] = cutText(root)
  for (const element of root.querySelectorAll('*')) {
    if (found.length >= clippedReported) break
    if (!(element instanceof HTMLElement) || !visible(element)) continue
    const style = getComputedStyle(element)
    if (visuallyHidden(element, style)) continue
    const inset = style.clipPath.startsWith('inset(')
    const cuts = (overflow: string) => inset || overflow === 'hidden' || overflow === 'clip'
    const truncated = style.textOverflow === 'ellipsis' || (style.getPropertyValue('-webkit-line-clamp') || 'none') !== 'none'
    // An ellipsis cuts a line short; a box less than half as tall as its text (the smallest font its text is set in, in
    // its own coordinates, so a rotated heading reads as drawn) hides the text instead. An inline box's height isn't a
    // clip (`clientHeight` is 0). Only a box that could hide its text measures the fonts it is set in.
    const size = truncated && style.display !== 'inline' && cuts(style.overflowY) ? textSize(element) : 0
    if (size > 0 && element.textContent.trim() !== '' && element.clientHeight * 2 < size) {
      // Whatever else was said of its glyphs, they are hidden whole.
      const said = found.findIndex(text => text.startsWith(describe(element)))
      const words = `${describe(element)} hides its text "${element.textContent.trim().slice(0, quotedWords)}": it shows ${element.clientWidth}×${element.clientHeight}px for text ${Math.round(size)}px tall`
      if (said >= 0) found[said] = words
      else found.push(words)
      continue
    }
    const vertical = cuts(style.overflowY) && !truncated && element.scrollHeight > element.clientHeight + 1
    const horizontal = cuts(style.overflowX) && !truncated && element.scrollWidth > element.clientWidth + 1
    if (!vertical && !horizontal) continue
    if (found.some(text => text.startsWith(describe(element)))) continue
    found.push(
      `${describe(element)} shows ${element.clientWidth}×${element.clientHeight}px of its ${element.scrollWidth}×${element.scrollHeight}px content`,
    )
  }
  return found
}
