// Card-level change status that isn't a footer band (probe call `craft`): status words centred at a card's foot that
// sit as loose text, rather than in a band across the card's bottom as the kit's cards draw them.
import {colorAlpha, describe, px} from '../paint.js'
import {shown} from './shared.js'

/** How far, in CSS px, a band's edges may fall short of the card's inner edges. */
const reach = 1.5
/** How far off the card's centre line, in CSS px, centred status words may sit. */
const centring = 4

/** Whether an element paints a surface or a rule: a fill, a background image, or a top edge. */
function paints(element: Element): boolean {
  const style = getComputedStyle(element)
  if (style.backgroundImage !== 'none' || colorAlpha(style.backgroundColor) > 0.01) return true
  return px(style.borderTopWidth) > 0 && style.borderTopStyle !== 'none' && colorAlpha(style.borderTopColor) > 0.01
}

/** Drawn content that may hold no text: a diagram, an image, a canvas. */
const graphic = 'svg, img, canvas, video'

/** The lowest bottom of what a card shows outside `except` (its text, in HTML or SVG, and its graphics), in CSS px. */
function contentBottom(card: Element, except: Element): number {
  let bottom = Number.NEGATIVE_INFINITY
  for (const element of card.querySelectorAll(graphic)) {
    if (!except.contains(element) && !element.parentElement?.closest('svg') && shown(element)) {
      bottom = Math.max(bottom, element.getBoundingClientRect().bottom)
    }
  }
  const walker = document.createTreeWalker(card, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!parent || except.contains(parent) || !node.textContent?.trim() || !shown(parent)) continue
    const range = document.createRange()
    range.selectNodeContents(node)
    for (const rect of range.getClientRects()) if (rect.height > 0) bottom = Math.max(bottom, rect.bottom)
  }
  return bottom
}

/**
 * Status words (`pk-status-text`) centred at the foot of the card around them, below everything else it shows, that no
 * band holds: no element between them and the card paints a surface or rule reaching the card's inner sides and
 * bottom. Status in a header, beside a row or in SVG isn't a card's footer and is left out.
 */
export function looseStatuses(root: Element): {card: string; status: string}[] {
  const found: {card: string; status: string}[] = []
  for (const words of root.querySelectorAll('.pk-status-text')) {
    if (words.closest('svg') || !words.textContent.trim() || !shown(words)) continue
    const card = words.parentElement?.closest('[data-entity-id], [data-projections-unit]')
    if (!card) continue
    const box = card.getBoundingClientRect()
    const status = words.getBoundingClientRect()
    if (Math.abs((status.left + status.right) / 2 - (box.left + box.right) / 2) > centring) continue
    if (contentBottom(card, words) > status.top + 1) continue
    const style = getComputedStyle(card)
    const inner = {
      left: box.left + px(style.borderLeftWidth),
      right: box.right - px(style.borderRightWidth),
      bottom: box.bottom - px(style.borderBottomWidth),
    }
    let banded = false
    for (let element = words.parentElement; element && element !== card; element = element.parentElement) {
      const band = element.getBoundingClientRect()
      const spans =
        Math.abs(band.left - inner.left) <= reach &&
        Math.abs(band.right - inner.right) <= reach &&
        Math.abs(band.bottom - inner.bottom) <= reach
      if (spans && paints(element)) {
        banded = true
        break
      }
    }
    if (!banded) found.push({card: describe(card), status: describe(words.parentElement ?? words)})
  }
  return found
}
