// How far a kit card's content sits from its top and bottom edges (probe call `cardInsets`).
import type {CardInsets} from '../types.js'
import {cardInsetSteps} from '../constants.js'
import {colorAlpha, describe, visible, visuallyHidden} from './paint.js'

/** The kit's cards (`EntityCard`): flex columns, so each child keeps its own margins and the children stack in order. */
const cardSelector = '.pk-entity-card'

const px = (value: string) => Number.parseFloat(value) || 0

/** A vertical extent in the viewport. */
interface Extent {
  top: number
  bottom: number
}

/** The nearest element from `element` up that isn't inline: the block whose lines an inline element's text is set in. */
function blockOf(element: Element): Element {
  for (let owner: Element | null = element; owner; owner = owner.parentElement) {
    if (!getComputedStyle(owner).display.startsWith('inline')) return owner
  }
  return element
}

/**
 * The atomic inline box a block sits in (`inline-flex`, `inline-block`), through inline elements only: a box set on its
 * parent's line, whatever lines it lays out inside.
 */
function atomicAround(block: Element): Element | undefined {
  for (let around = block.parentElement; around; around = around.parentElement) {
    const {display} = getComputedStyle(around)
    if (!display.startsWith('inline')) return undefined
    if (display !== 'inline') return around
  }
  return undefined
}

/**
 * The element whose line boxes a run of text sits in: the nearest that isn't inline, as an inline element (inline code,
 * set to `line-height: 0` so it never grows its line) takes the line its block lays out. A block inside an atomic inline
 * box (a word set whole, `BreakableText`, whose text is a block of the font's own height) sits on the line around that
 * box, which is the one that reaches the card's edge.
 */
function lineOwner(element: Element): Element {
  let owner = blockOf(element)
  for (let atomic = atomicAround(owner); atomic?.parentElement; atomic = atomicAround(owner)) owner = blockOf(atomic.parentElement)
  return owner
}

/** The line boxes of a card's visible text: each run's content area grown to its line's height (`scale` times it). */
function lineBoxes(card: Element, scale: number): Extent[] {
  const boxes: Extent[] = []
  const walker = document.createTreeWalker(card, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!node.textContent?.trim() || !parent || !visible(parent)) continue
    const style = getComputedStyle(parent)
    if (visuallyHidden(parent, style)) continue
    const range = document.createRange()
    range.selectNodeContents(node)
    for (const rect of range.getClientRects()) {
      if (!rect.height) continue
      const line = getComputedStyle(lineOwner(parent)).lineHeight
      const lineHeight = line === 'normal' ? rect.height : px(line) * scale
      const leading = (lineHeight - rect.height) / 2
      boxes.push({top: rect.top - leading, bottom: rect.bottom + leading})
    }
  }
  return boxes
}

/** Whether a background image shows: a gradient with a stop that isn't transparent, or an image. */
function paintsImage(image: string): boolean {
  if (image === 'none') return false
  if (!image.includes('gradient(')) return true
  return [...image.matchAll(/(?:rgba?|hsla?|oklch|oklab|lab|lch|color)\([^()]*\)/gu)].some(([color]) => colorAlpha(color) > 0)
}

/**
 * The extents an element paints of its own: its whole box for a fill or a drawing (an icon, an image), else only the
 * edges it draws, so a section ruled off above by a border reaches no lower than that rule.
 */
function paintedExtents(element: Element): Extent[] {
  const {top, bottom, height} = element.getBoundingClientRect()
  if (!height) return []
  const drawing = element instanceof SVGSVGElement || element instanceof HTMLImageElement || element instanceof HTMLCanvasElement
  if (drawing) return [{top, bottom}]
  if (element instanceof SVGElement) return []
  const style = getComputedStyle(element)
  if (colorAlpha(style.backgroundColor) > 0 || paintsImage(style.backgroundImage)) return [{top, bottom}]
  const drawn = (side: 'top' | 'right' | 'bottom' | 'left') =>
    px(style.getPropertyValue(`border-${side}-width`)) > 0 && style.getPropertyValue(`border-${side}-style`) !== 'none'
  if (drawn('left') || drawn('right')) return [{top, bottom}]
  return [
    ...(drawn('top') ? [{top, bottom: top + px(style.borderTopWidth)}] : []),
    ...(drawn('bottom') ? [{top: bottom - px(style.borderBottomWidth), bottom}] : []),
  ]
}

/** The extents a card's descendants paint (`paintedExtents`), outside any drawing: chips, bands, rules, icons. */
function paintedBoxes(card: Element): Extent[] {
  return [...card.querySelectorAll('*')].flatMap(element => {
    if (element.parentElement?.closest('svg') || !visible(element)) return []
    return visuallyHidden(element, getComputedStyle(element)) ? [] : paintedExtents(element)
  })
}

/** How much taller than its children a row of cards stretched a card, CSS px: free room no child or gap takes. */
function stretchedBy(card: HTMLElement): number {
  const style = getComputedStyle(card)
  const inner = card.clientHeight - px(style.paddingTop) - px(style.paddingBottom)
  const children = [...card.children].filter(child => {
    const own = getComputedStyle(child)
    return own.display !== 'none' && own.position !== 'absolute' && own.position !== 'fixed'
  })
  const taken = children.reduce((sum, child) => {
    const own = getComputedStyle(child)
    return sum + (child instanceof HTMLElement ? child.offsetHeight : 0) + px(own.marginTop) + px(own.marginBottom)
  }, 0)
  const gaps = Math.max(0, children.length - 1) * px(style.rowGap)
  return Math.max(0, inner - taken - gaps)
}

/**
 * Each visible kit card's insets, CSS px: from its inner top edge to the top of what it draws first (a line box of
 * text, or a box it paints), and from the bottom of what it draws last to its inner bottom edge, less any room a row of
 * cards stretched it by, which belongs to the row's alignment, not the card. A card drawn scaled (a fitted canvas) is
 * measured at its own size.
 */
export function cardInsets(): CardInsets[] {
  return [...document.querySelectorAll<HTMLElement>(cardSelector)].flatMap(card => {
    if (!visible(card) || !card.offsetHeight) return []
    const box = card.getBoundingClientRect()
    const scale = box.height / card.offsetHeight
    const drawn = [...lineBoxes(card, scale), ...paintedBoxes(card)]
    if (!drawn.length) return []
    const style = getComputedStyle(card)
    const innerTop = box.top + px(style.borderTopWidth) * scale
    const innerBottom = box.bottom - px(style.borderBottomWidth) * scale
    const top = Math.min(...drawn.map(extent => extent.top))
    const bottom = Math.max(...drawn.map(extent => extent.bottom))
    const round = (value: number) => Math.round(value * cardInsetSteps) / cardInsetSteps
    return [{card: describe(card), top: round((top - innerTop) / scale), bottom: round((innerBottom - bottom) / scale - stretchedBy(card))}]
  })
}
