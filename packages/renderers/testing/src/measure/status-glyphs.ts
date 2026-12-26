// Text characters drawn as a change's status where the kit's change icons belong (probe call `statusGlyphs`).
import type {StatusGlyph, StatusGlyphProblem} from '../types.js'
import {describe, visible, visuallyHidden} from './paint.js'
import {listedFindings} from '../constants.js'

/**
 * Where a change is marked: an element that carries a change (the kit's `data-change` and friends, `del`, `ins`) or
 * draws a status (a footer band, a status cell, tab or word, a value's or chip's sign). A glyph drawn here stands for
 * the change; elsewhere a lone `-` or `~` is a document's own text, such as a cell with no value.
 */
const changeMarked = [
  "[data-change]:not([data-change='unchanged'])",
  '[data-change-status]',
  '[data-change-hue]',
  '[data-chip-change]',
  "[data-paint='false']",
  'del',
  'ins',
  '[data-change-footer]',
  '[data-projections-changed-value]',
  '.pk-status-text',
  '.pk-svg-status',
  '.pk-change-status',
  '.pk-status-tab',
  '.pk-status-part',
  '.pk-value-sign',
  '.pk-chip-sign',
].join(', ')

/**
 * Text a document holds: code, and a value's words as the kit sets them (`BreakableText`), its own characters, not
 * marks drawn beside them. A `+` a word diff inserted into a pattern is the value's.
 */
const valueText = 'code, pre, .pk-token, .pk-breakable, .pk-unbreakable, .pk-code-value'

/** A sign that says a change: plus, minus (either), tilde, plus-minus, or a replacement's two signs. */
const sign = String.raw`\+\/[−-]|[−-]\/\+|[+−\-~±]`
/** The words a status says its change in (the kit's `statusLabels`, and the words a domain puts beside them). */
const statusWords = '(?:Added|Removed|Modified|Renamed|Moved|Changed|Created|Deleted|Updated|Replaced)'

const glyphAlone = new RegExp(`^(?:${sign})$`, 'u')
/** A sign, or the renamed arrow, before a status word. */
const glyphBeforeWord = new RegExp(String.raw`^(?:\+\/[−-]|[−-]\/\+|[+−\-~±→])\s*${statusWords}\b`, 'u')
const signBeforeValue = new RegExp(`^(?:${sign})\\s+\\D`, 'u')
const tildeBeforeCount = /^~\s*\d/u

/**
 * What is wrong with one run of drawn text, if anything, `marked` when it is drawn where a change is (`changeMarked`):
 * - `before-word`, anywhere: a glyph before a status word (`− Removed`, `~ Modified`, `→ Renamed`), which says the
 *   change twice, the glyph reading as a change of the word ("removed was removed");
 * - `alone`, where a change is marked: a sign drawn as the whole status (`+`, `−`, `~`, `−/+`);
 * - `before-value`, where a change is marked: a sign and a space before what changed (`+ lodash`);
 * - `count`, where a change is marked: a tilde before a number (`~3`), which reads as "about 3".
 *
 * A signed quantity (`+9 lines`, `−340 B`, `+3`) states the change itself and passes, as does an arrow between two
 * values (`77 → 158 lines`).
 */
export function statusGlyphProblem(text: string, marked: boolean): StatusGlyphProblem | undefined {
  const drawn = text.replaceAll(/\s+/gu, ' ').trim()
  if (!drawn) return undefined
  if (glyphBeforeWord.test(drawn)) return 'before-word'
  if (!marked) return undefined
  if (glyphAlone.test(drawn)) return 'alone'
  if (tildeBeforeCount.test(drawn)) return 'count'
  if (signBeforeValue.test(drawn)) return 'before-value'
  return undefined
}

/** Whether a text node is drawn where it can be seen: its element visible, it not visually hidden, and it taking room. */
function drawnText(node: Text, element: Element): boolean {
  if (element.closest('[inert], [hidden], title, desc, script, style')) return false
  if (!visible(element)) return false
  for (let at: Element | null = element; at; at = at.parentElement) {
    if (at.classList.contains('sr-only') || visuallyHidden(at, getComputedStyle(at))) return false
  }
  const range = document.createRange()
  range.selectNodeContents(node)
  const box = range.getBoundingClientRect()
  return box.width > 0 && box.height > 0
}

/**
 * Every run of visible text that draws a change's status as a text character (`statusGlyphProblem`): each text node,
 * HTML or SVG, read with the text of the element it is in, so a sign split from its word by markup (`<span>−</span>
 * Removed`) reads as drawn. At most `listedFindings`.
 */
export function statusGlyphs(): StatusGlyph[] {
  const found: StatusGlyph[] = []
  const seen = new Set<Element>()
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node && found.length < listedFindings; node = walker.nextNode()) {
    if (!(node instanceof Text)) continue
    const text = node
    const element = text.parentElement
    if (!element || !text.data.trim()) continue
    // A document's own text (a `-` token in a signature) is its, whatever change it is in; a mark drawn beside it is an
    // element of its own, hidden from assistive technology, which hears the change in words.
    if (element.closest(valueText) !== null && !element.matches('[aria-hidden="true"]')) continue
    const marked = element.closest(changeMarked) !== null
    const own = statusGlyphProblem(text.data, marked)
    // A glyph in an element of its own (a sign, or the renamed arrow), then the status word after it: read with the text
    // drawn after it. An arrow between two values is followed by a value, never a status word, so it passes.
    const split = !own && (glyphAlone.test(text.data.trim()) || text.data.trim() === '→')
    const after = split ? followingText(text) : undefined
    const problem = own ?? (after === undefined ? undefined : statusGlyphProblem(`${text.data} ${after}`, marked))
    if (!problem || seen.has(element) || !drawnText(text, element)) continue
    seen.add(element)
    found.push({
      element: where(element),
      text: (problem === own ? text.data : `${text.data} ${after}`).replaceAll(/\s+/gu, ' ').trim(),
      problem,
    })
  }
  return [...found, ...filledMarks(listedFindings - found.length)]
}

/** The change icons (the kit's `statusIcons`, and `moved`), HTML (`Icon`) or SVG (`SvgIcon`). */
const changeIcons = ['added', 'removed', 'modified', 'renamed', 'moved'].map(name => `[data-icon="${name}"]`).join(', ')

/**
 * Where a change icon is a status, and keeps its filled, circled badge: a status part beside its word, a status cell,
 * tab, band or footer, or a status line (the kit's `ChangeStatus`, `ChangeGlyph`, `StatusTab`, `ChangeFooter` and
 * `SvgChangeStatus`), or a badge.
 */
const statusPrimitives = [
  '[data-change-status]',
  '.pk-status-part',
  '.pk-status-tab',
  '.pk-change-status',
  '.pk-svg-status',
  '[data-change-footer]',
  '.badge',
].join(', ')

/**
 * Every change icon drawn filled (its badge, the default) outside a status: a mark of what changed, where its bare glyph
 * belongs (`filled-mark`), one per element, at most `most`.
 */
function filledMarks(most: number): StatusGlyph[] {
  const found: StatusGlyph[] = []
  for (const icon of document.querySelectorAll(changeIcons)) {
    if (found.length >= most) break
    const variant = icon.getAttribute('data-icon-variant')
    if ((variant !== null && variant !== 'filled') || icon.closest(statusPrimitives) || !visible(icon)) continue
    if (icon.closest('[inert], [hidden]')) continue
    found.push({element: where(icon), text: icon.getAttribute('data-icon') ?? '', problem: 'filled-mark'})
  }
  return found
}

/** An element described, with the entity it is drawn in when it is part of one. */
function where(element: Element): string {
  const entity = element.closest('[data-entity-id]')
  return entity && entity !== element ? `${describe(element)} in ${describe(entity)}` : describe(element)
}

/** The text drawn right after a text node within its block: the next text node with something in it that is drawn. */
function followingText(text: Text): string | undefined {
  const walker = document.createTreeWalker(
    text.parentElement?.closest('p, li, td, th, div, text, dd, dt') ?? document.body,
    NodeFilter.SHOW_TEXT,
  )
  walker.currentNode = text
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const element = node.parentElement
    if (!element || !(node instanceof Text) || !node.data.trim()) continue
    if (element.closest('.sr-only, title, desc') || !drawnText(node, element)) continue
    return node.data
  }
  return undefined
}
