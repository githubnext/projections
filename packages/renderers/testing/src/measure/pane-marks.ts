// What each item of a held pane marks (probe call `paneMarks`): the status words it shows, and the change hues of its
// edge and of the band that holds those words.
import type {AccentFamily, ChangeFamily, PaneMark} from '../types.js'
import {describe, normalizeColors, px, visible, visuallyHidden} from './paint.js'
import {familyHues, familyOf, paintsOf} from './accents/hues.js'

const statusWords = /\b(?:Added|Removed|Modified|Renamed|Moved)\b/gu
const changeFamilies: ReadonlySet<AccentFamily> = new Set(['added', 'removed', 'modified', 'moved'])
/** How far, in CSS px, an edge's box may lie inside or outside its item's and still be that item's edge. */
const edgeSlack = 4
/** The tallest a chip, pill or tag is, in CSS px (its status tab included): anything taller is a card. */
const tallestChip = 48

const isChange = (family: AccentFamily): family is ChangeFamily => changeFamilies.has(family)

/** Whether `element` is part of `unit` itself, not of another item drawn inside it. */
const ownPart = (unit: Element, element: Element) => element.closest('[data-entity-id]') === unit

const sameBox = (a: DOMRect, b: DOMRect) =>
  Math.abs(a.left - b.left) <= edgeSlack &&
  Math.abs(a.top - b.top) <= edgeSlack &&
  Math.abs(a.right - b.right) <= edgeSlack &&
  Math.abs(a.bottom - b.bottom) <= edgeSlack

/**
 * The hues an element's own edge is drawn in, all the way round: a border of one hue on every side it draws (three at
 * least, as a table's row leaves its left edge to its first cell), an inset or
 * outset shadow with no offset (a ring, as `pk-region` draws), or an SVG stroke. A shadow offset to one side (a stripe
 * along the leading edge) or one side's border is an accent beside the edge, not the edge.
 */
function edgeHues(element: Element, style: CSSStyleDeclaration, hues: Map<AccentFamily, number>): AccentFamily[] {
  const found: (AccentFamily | undefined)[] = []
  if (element instanceof SVGGeometryElement) {
    if (style.stroke !== 'none' && px(style.strokeWidth) > 0) found.push(familyOf(style.stroke, hues))
    return found.filter(family => family !== undefined)
  }
  // The sides it draws: a row in a table may leave one to the cell beside it, as the kit's do.
  const sides = ['top', 'right', 'bottom', 'left']
    .filter(side => style.getPropertyValue(`border-${side}-style`) !== 'none' && px(style.getPropertyValue(`border-${side}-width`)) > 0)
    .map(side => familyOf(style.getPropertyValue(`border-${side}-color`), hues))
  if (sides.length >= 3 && sides[0] !== undefined && sides.every(side => side === sides[0])) found.push(sides[0])
  for (const shadow of style.boxShadow === 'none' ? [] : normalizeColors(style.boxShadow).split(/,(?![^(]*\))/u)) {
    const color = /rgba?\([^)]*\)|#[0-9a-f]{6,8}\b/iu.exec(shadow)?.[0] ?? ''
    const [x = 0, y = 0, , spread = 0] = shadow
      .replace(color, '')
      .split(/\s+/u)
      .filter(part => /^-?[\d.]+px$/u.test(part))
      .map(px)
    if (x === 0 && y === 0 && spread > 0) found.push(familyOf(color, hues))
  }
  return found.filter(family => family !== undefined)
}

const contains = (outer: DOMRect, inner: DOMRect) =>
  inner.left >= outer.left - 1 && inner.top >= outer.top - 1 && inner.right <= outer.right + 1 && inner.bottom <= outer.bottom + 1

/**
 * Every visible item (an element with `data-entity-id` that isn't part of another) that shows status words: those words,
 * the change hues its edge is painted in (a border, inset shadow or SVG stroke on an element as large as the item, or
 * its `::before` or `::after`), and the change hues of the surfaces across it behind its words (a band's fill or
 * background, the item's own tint; not a badge's). A rule or tint that has faded out paints no hue.
 */
export function paneMarks(): PaneMark[] {
  const hues = familyHues()
  const marks: PaneMark[] = []
  for (const unit of document.querySelectorAll('[data-entity-id]')) {
    if (unit.parentElement?.closest('[data-entity-id]') || !visible(unit)) continue
    const words: string[] = []
    const wordBoxes: DOMRect[] = []
    const walker = document.createTreeWalker(unit, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement
      if (!parent || !ownPart(unit, parent) || !visible(parent) || visuallyHidden(parent, getComputedStyle(parent))) continue
      const found = node.textContent?.match(statusWords)
      if (!found) continue
      words.push(...found)
      const range = document.createRange()
      range.selectNodeContents(node)
      wordBoxes.push(range.getBoundingClientRect())
    }
    if (!words.length) continue
    const box = unit.getBoundingClientRect()
    const edge = new Set<ChangeFamily>()
    const band = new Set<ChangeFamily>()
    for (const element of [unit, ...unit.querySelectorAll('*')]) {
      if (!ownPart(unit, element)) continue
      const own = element.getBoundingClientRect()
      const framing = sameBox(own, box)
      // A band spans the item, as its tint does; a badge or pill holding the words is not the item's band.
      const behindWords = own.width >= box.width - 2 * edgeSlack && wordBoxes.some(word => contains(own, word))
      if (!framing && !behindWords) continue
      // Text says a change in its hue; only what encloses the words is their band.
      const text = element instanceof SVGTextContentElement
      const sources: [CSSStyleDeclaration, boolean][] = [[getComputedStyle(element), false]]
      if (element instanceof HTMLElement) {
        for (const pseudo of ['::before', '::after']) {
          const style = getComputedStyle(element, pseudo)
          if (style.content !== 'none' && style.content !== 'normal') sources.push([style, true])
        }
      }
      for (const [style, pseudo] of sources) {
        if (framing) for (const family of edgeHues(element, style, hues)) if (isChange(family)) edge.add(family)
        if (!behindWords || text) continue
        for (const paint of paintsOf(element, style, hues, pseudo)) {
          if (isChange(paint.family) && ['background-color', 'background-image', 'fill'].includes(paint.property)) band.add(paint.family)
        }
      }
    }
    marks.push({
      id: unit.getAttribute('data-entity-id') ?? '',
      element: describe(unit),
      card: box.height > tallestChip,
      words: [...new Set(words)],
      edge: [...edge],
      band: [...band],
    })
  }
  return marks
}
