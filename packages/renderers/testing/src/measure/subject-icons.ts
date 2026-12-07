// Subject icons that are exposed to assistive technology, that stand without their word, or that sit in a row (probe
// call `subjectIcons`).
import type {SubjectIconPlacement} from '../types.js'
import {describe, visible, visuallyHidden} from './paint.js'

/**
 * The SDK's `subjectIconNames`, spelled out: the probe imports nothing from the SDK (a test holds the two lists equal).
 * What kind of thing a section holds or a card is, drawn before a section's title or a card's kind word.
 */
export const subjectIcons: readonly string[] = [
  'host',
  'policy',
  'workload',
  'credential',
  'process',
  'file',
  'network',
  'module',
  'bytecode',
  'namespace',
  'application',
  'route',
  'command',
  'package',
  'table',
  'schema',
  'event',
  'job',
  'symbol',
  'page',
  'plugin',
  'setting',
  'other',
]

/**
 * Where a subject icon never goes: a row or cell of a table or grid, a fact's label or value, a relationship row, a
 * list of values, a chip or a change status (HTML or SVG). A subject leads a section's title or a card's kind word, nothing else.
 */
const rows = [
  'tr',
  'td',
  'th',
  'dd',
  '.pk-fact > dt',
  '[role="row"]',
  '[role="cell"]',
  '[role="gridcell"]',
  '[role="rowheader"]',
  '[role="columnheader"]',
  '.pk-relationship',
  '.pk-value-list',
  '.pk-status-text',
  '[data-change-status]',
  '[data-projections-surface="chip"]',
  '[data-projections-surface="status"]',
].join(', ')

/** How many ancestors up an icon's word may be: past a wrapper that holds only the icon, to the line it leads. */
const wordReach = 3

/** A text node's boxes, if it is painted: its own lines in HTML, its element's box in SVG. */
function textBoxes(text: Text): DOMRect[] {
  const parent = text.parentElement
  if (!parent || !visible(parent) || visuallyHidden(parent, getComputedStyle(parent))) return []
  if (parent instanceof SVGElement) return [parent.getBoundingClientRect()]
  const range = document.createRange()
  range.selectNodeContents(text)
  return [...range.getClientRects()]
}

/**
 * Whether a word sits on the icon's line, beside it: text with a letter or digit, in one of its nearest ancestors (up
 * to `wordReach`), whose box spans the icon's middle and starts or ends within two icon widths of it.
 */
function hasWord(icon: Element): boolean {
  const box = icon.getBoundingClientRect()
  const middle = box.top + box.height / 2
  const reach = 2 * Math.max(box.width, 1)
  let line = icon.parentElement
  for (let step = 0; line && step < wordReach; step++, line = line.parentElement) {
    const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (!(node instanceof Text) || !/[\p{L}\p{N}]/u.test(node.data)) continue
      for (const text of textBoxes(node)) {
        const gap = Math.max(text.left - box.right, box.left - text.right)
        if (text.top <= middle && text.bottom >= middle && gap <= reach) return true
      }
    }
  }
  return false
}

/**
 * Every visible subject icon (an HTML or SVG `data-icon`, or a graph card's `data-card-icon`, naming a subject) that is
 * visible to assistive technology (no `aria-hidden="true"` on it or an ancestor), that has no word on its line, or that
 * sits in a row, cell, chip, value or status.
 */
export function subjectIconPlacements(root: Element = document.body): SubjectIconPlacement[] {
  const found: SubjectIconPlacement[] = []
  for (const icon of root.querySelectorAll('[data-icon], [data-card-icon]')) {
    const name = icon.getAttribute('data-card-icon') ?? icon.getAttribute('data-icon') ?? ''
    // A graph card's icon is the one finding, not the SVG icon it draws.
    if (!subjectIcons.includes(name) || icon.parentElement?.closest('[data-card-icon]') || !visible(icon)) continue
    const holder = icon.closest('[data-entity-id]') ?? icon.parentElement ?? icon
    const element = describe(holder)
    if (!icon.closest('[aria-hidden="true"]')) found.push({element, icon: name, problem: 'exposed'})
    if (!hasWord(icon)) found.push({element, icon: name, problem: 'wordless'})
    if (icon.closest(rows)) found.push({element, icon: name, problem: 'row'})
  }
  return found.slice(0, 20)
}
