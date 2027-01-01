// The text a change region, row or band draws on its own surface (probe call `insets`).
import {visible, visuallyHidden} from './paint.js'
import {paints, wraps} from './bands.js'

/**
 * Whether an element is a label: its text box trimmed to its capitals (`text-box`, the kit's `pk-label`) around words
 * alone, centred in its box by its own padding, which the label-centering check measures. A trimmed box holding blocks
 * (a stack of lines) centres none of them.
 */
function label(element: Element): boolean {
  const trim = getComputedStyle(element).getPropertyValue('text-box-trim')
  return trim !== '' && trim !== 'none' && ![...element.children].some(child => !getComputedStyle(child).display.startsWith('inline'))
}

/**
 * The text a region draws on its own tint: in no region inside it, on no surface of its own there (a status band, a
 * pill) and in no label (in a band, no label on one line: one that `wraps` is the band's to keep from its lines),
 * shown, and not visually hidden.
 */
export function ownText(region: Element, band: boolean): Text[] {
  // What the region's own text stops at: a region or surface inside it, or a label (one on one line, in a band).
  const stops = (inner: Element) =>
    inner.hasAttribute('data-change') || paints(getComputedStyle(inner)) || (label(inner) && !(band && wraps(inner)))
  const texts: Text[] = []
  const walker = document.createTreeWalker(region, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    if (!(node instanceof Text) || !node.data.trim() || !parent) continue
    let inner: Element | null = parent
    while (inner && inner !== region && !stops(inner)) inner = inner.parentElement
    if (inner !== region) continue
    const style = getComputedStyle(parent)
    if (style.visibility === 'hidden' || visuallyHidden(parent, style) || !visible(parent)) continue
    texts.push(node)
  }
  return texts
}
