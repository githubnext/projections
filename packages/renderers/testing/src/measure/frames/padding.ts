// Text drawn against the inside of the box that frames it, with no padding between them (probe call `frames`).
import type {CoveredFrame} from '../../types.js'
import {framePaddingFloor, framePaddingQuote, framePaddingSteps, overflowSlack} from '../../constants.js'
import {describe, px, visible, visuallyHidden} from '../paint.js'
import {paddingBox} from '../text-geometry.js'
import {drawsSide, type Side} from './sides.js'
import {offSystem} from '../off-system.js'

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

/** What is drawn of a line, and on which sides a scroll box's edge cut it there (`drawnPart`). */
interface Drawn {
  rect: DOMRect
  scrolled: Record<(typeof lineSides)[number], boolean>
}

/**
 * The part of a line that is drawn: cut to the padding box (and any clip margin) of each box between its text and its
 * frame that clips what overflows it (a word set whole and cut with an ellipsis, `pk-unbreakable`, hides the rest of its
 * line), on each axis it clips, or `undefined` when none of it is; and the sides where that cut is a scroll box's edge
 * with more to scroll to, where the line runs on out of view. The frame's own clipping isn't applied: a line that runs
 * under its edge (a row scrolled sideways) is told apart by its gap.
 */
function drawnPart(line: DOMRect, element: Element, frame: Element): Drawn | undefined {
  let [left, right, top, bottom] = [line.left, line.right, line.top, line.bottom]
  const scrolled = {left: false, right: false}
  for (let node: Element | null = element; node && node !== frame; node = node.parentElement) {
    const style = getComputedStyle(node)
    const [across, down] = [style.overflowX !== 'visible', style.overflowY !== 'visible']
    if (!(across || down) || !(node instanceof HTMLElement) || style.display === 'inline' || style.display === 'contents') continue
    const box = paddingBox(node, style)
    if (across) {
      const scrolls = ['auto', 'scroll'].includes(style.overflowX) && node.scrollWidth > node.clientWidth + overflowSlack
      if (box.left > left) [left, scrolled.left] = [box.left, scrolls]
      if (box.right < right) [right, scrolled.right] = [box.right, scrolls]
    }
    if (down) [top, bottom] = [Math.max(top, box.top), Math.min(bottom, box.bottom)]
    if (right <= left || bottom <= top) return undefined
  }
  return {rect: new DOMRect(left, top, right - left, bottom - top), scrolled}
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
 * the frame hides (`drawnPart`), nor a line that runs on past a scroll box's edge flush with the frame's. Text in SVG, in a form control, or
 * seen only by assistive technology isn't measured. Reported once per frame and side.
 */
export function unpaddedText(root: Element = document.body): CoveredFrame[] {
  const found = new Map<string, CoveredFrame>()
  const exempt = offSystem(root)
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent?.trim()
    const parent = node.parentElement
    if (!text || !parent || parent.closest('svg, select, textarea') || exempt(parent) || !visible(parent)) continue
    if (visuallyHidden(parent, getComputedStyle(parent))) continue
    const frame = frameOf(parent)
    if (!frame || !(frame instanceof HTMLElement) || !frame.offsetWidth) continue
    const scale = frame.getBoundingClientRect().width / frame.offsetWidth
    const range = document.createRange()
    range.selectNodeContents(node)
    for (const whole of range.getClientRects()) {
      if (!whole.width || !whole.height) continue
      // Only what is drawn of it: text a box inside the frame cuts short is hidden past that box's end.
      const drawn = drawnPart(whole, parent, frame)
      if (!drawn) continue
      for (const side of lineSides) {
        const gap = gapTo(drawn.rect, frame, side, scale)
        const key = `${describe(frame)} ${side}`
        if (gap <= -overflowSlack || gap >= framePaddingFloor || found.has(key)) continue
        // A line that runs on out of view past a scroll box's edge flush with the frame's runs under the frame's edge,
        // as it does where the frame itself scrolls; a scroll box set in from the frame keeps its padding check.
        if (drawn.scrolled[side] && Math.abs(gap) <= overflowSlack && gapTo(whole, frame, side, scale) <= -overflowSlack) continue
        const words = text.length > framePaddingQuote ? `${text.slice(0, framePaddingQuote)}…` : text
        found.set(key, {element: describe(frame), text: words, side, inset: Math.round(gap * framePaddingSteps) / framePaddingSteps})
      }
    }
  }
  return [...found.values()]
}
