// Text drawn against the inside of the box that frames it, with no padding between them (probe call `frames`).
import type {CoveredFrame} from '../../types.js'
import {framePaddingFloor, framePaddingQuote, framePaddingSteps, overflowSlack} from '../../constants.js'
import {describe, px, visible, visuallyHidden} from '../paint.js'
import {drawsSide, type Side} from './sides.js'

/** The sides a line of text is measured from: its start and end. Above and below, a line box's leading is its room. */
const lineSides = ['left', 'right'] as const

/**
 * Whether an element frames what it holds: a block-level box that draws an edge on both its sides, as a group or card
 * does. An inline box with an edge (a chip, a tag) lays its text out in its own padding, and is measured inside its
 * line's frame instead.
 */
function framing(element: Element): boolean {
  if (element instanceof SVGElement) return false
  const style = getComputedStyle(element)
  if (style.display.startsWith('inline') || style.display === 'contents' || style.display === 'none') return false
  return lineSides.every(side => drawsSide(style, side))
}

/** The nearest box that frames a text (`framing`), below the document's root. */
function frameOf(element: Element): Element | undefined {
  for (let frame: Element | null = element; frame && frame !== document.documentElement; frame = frame.parentElement) {
    if (framing(frame)) return frame
  }
  return undefined
}

/**
 * The part of a line that is drawn: cut to each box between its text and its frame that clips what overflows it (a word
 * set whole and cut with an ellipsis, `pk-unbreakable`, hides the rest of its line), or `undefined` when none of it is.
 * The frame's own clipping isn't applied: a line that runs under its edge (a row scrolled sideways) is told apart by
 * its gap.
 */
function drawnPart(line: DOMRect, element: Element, frame: Element): DOMRect | undefined {
  let [left, right] = [line.left, line.right]
  for (let node: Element | null = element; node && node !== frame; node = node.parentElement) {
    if (getComputedStyle(node).overflowX === 'visible') continue
    const box = node.getBoundingClientRect()
    ;[left, right] = [Math.max(left, box.left), Math.min(right, box.right)]
  }
  return right > left ? new DOMRect(left, line.top, right - left, line.height) : undefined
}

/** How far a line is from its frame's inside on one side, CSS px: negative where it runs under the edge (scrolled). */
function gapTo(line: DOMRect, frame: Element, side: Side, scale: number): number {
  const style = getComputedStyle(frame)
  const box = frame.getBoundingClientRect()
  const border = px(style.getPropertyValue(`border-${side}-width`)) * scale
  const gap = side === 'left' ? line.left - (box.left + border) : box.right - border - line.right
  return gap / scale
}

/**
 * Text whose line comes within `framePaddingFloor` of a side of the box that frames it (`framing`): bare content in a
 * group (a matrix's row labels against its edge) or a card that sets nothing in from its edge. A line that runs under
 * the edge (a row scrolled sideways) isn't padding's to keep, and isn't counted; nor is the part of a line a box inside
 * the frame hides (`drawnPart`). Text in SVG, in a form control, or
 * seen only by assistive technology isn't measured. Reported once per frame and side.
 */
export function unpaddedText(root: Element = document.body): CoveredFrame[] {
  const found = new Map<string, CoveredFrame>()
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent?.trim()
    const parent = node.parentElement
    if (!text || !parent || parent.closest('svg, select, textarea') || !visible(parent)) continue
    if (visuallyHidden(parent, getComputedStyle(parent))) continue
    const frame = frameOf(parent)
    if (!frame || !(frame instanceof HTMLElement) || !frame.offsetWidth) continue
    const scale = frame.getBoundingClientRect().width / frame.offsetWidth
    const range = document.createRange()
    range.selectNodeContents(node)
    for (const whole of range.getClientRects()) {
      if (!whole.width || !whole.height) continue
      // Only what is drawn of it: text a box inside the frame cuts short is hidden past that box's end.
      const line = drawnPart(whole, parent, frame)
      if (!line) continue
      for (const side of lineSides) {
        const gap = gapTo(line, frame, side, scale)
        const key = `${describe(frame)} ${side}`
        if (gap <= -overflowSlack || gap >= framePaddingFloor || found.has(key)) continue
        const words = text.length > framePaddingQuote ? `${text.slice(0, framePaddingQuote)}…` : text
        found.set(key, {element: describe(frame), text: words, side, inset: Math.round(gap * framePaddingSteps) / framePaddingSteps})
      }
    }
  }
  return [...found.values()]
}
