// Lines that add a decorative color to another emphasis (probe call `craft`).
import {familyOf, type familyHues} from '../accents/hues.js'
import {changeMark, shown} from './shared.js'
import {boldWeight, channelMax, huedTextChroma, lineBucketPx, mixedEmphases, quotedLine} from '../../constants.js'
import {offSystem} from '../off-system.js'

/** The nearest ancestor that lays text out in lines of its own: not an inline box. */
function lineContainer(element: Element): Element {
  for (let node: Element | null = element; node; node = node.parentElement) {
    const display = getComputedStyle(node).display
    if (!display.startsWith('inline') && display !== 'contents') return node
  }
  return element
}

const monospace = /mono|menlo|consol|courier/iu

/**
 * Lines in a unit that add a decorative color to another emphasis, or use all three: a line's emphases are code (the
 * monospace font), bold, and a color that is a hue but not a change's (an accent, say) or a category's. Muted and subtle
 * text are plain: quieter, not emphasized. Lines are text runs on one baseline within one block; change marks within a
 * line and status words are left out, as is text in a subtree off the design system (`offSystem`).
 */
export function mixedLines(unit: Element, hues: ReturnType<typeof familyHues>): {line: string; treatments: string[]}[] {
  // By the block that lays the line out, then by the line's middle: two blocks alike in name are still two blocks.
  const lines = new Map<Element, Map<number, {texts: string[]; emphases: Set<string>}>>()
  const exempt = offSystem(unit)
  const walker = document.createTreeWalker(unit, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    const text = node.textContent?.trim()
    if (!parent || !text || parent.closest('svg') || parent.closest('.pk-status-part, .pk-status-tab') || exempt(parent)) continue
    if (!shown(parent)) continue
    const container = lineContainer(parent)
    // A change mark within the line is drawn to stand out; one around the whole line (a changed card, a row) isn't.
    const mark = parent.closest(changeMark)
    if (mark && mark !== container && container.contains(mark)) continue
    const style = getComputedStyle(parent)
    const family = familyOf(style.color, hues)
    // Text in a change's hue is a change mark drawn without its attribute; a category's color is the palette's.
    if (family !== undefined && family !== 'accent') continue
    const categorical = !!parent.closest('[data-projections-category]')
    const emphases = [
      ...(monospace.test(style.fontFamily) ? ['code'] : []),
      ...(Number(style.fontWeight) >= boldWeight ? ['bold'] : []),
      ...(!categorical && (family === 'accent' || huedText(style.color)) ? ['color'] : []),
    ]
    const range = document.createRange()
    range.selectNodeContents(node)
    for (const rect of range.getClientRects()) {
      if (rect.width <= 0) continue
      const block = lines.get(container) ?? new Map<number, {texts: string[]; emphases: Set<string>}>()
      const middle = Math.round((rect.top + rect.bottom) / 2 / lineBucketPx)
      const line = block.get(middle) ?? {texts: [], emphases: new Set()}
      line.texts.push(text)
      for (const emphasis of emphases) line.emphases.add(emphasis)
      block.set(middle, line)
      lines.set(container, block)
    }
  }
  return [...lines.values()]
    .flatMap(block => [...block.values()])
    .filter(line => (line.emphases.has('color') && line.emphases.size >= 2) || line.emphases.size >= mixedEmphases)
    .map(line => ({line: line.texts.join(' ').slice(0, quotedLine), treatments: [...line.emphases]}))
}

/** Whether a computed color (`rgb()`, or `color(srgb …)` from 0 to 1) is a hue rather than a neutral. */
function huedText(color: string): boolean {
  const scale = color.startsWith('color(') ? channelMax : 1
  const values = (color.match(/[\d.]+/gu) ?? []).map(Number).filter(value => !Number.isNaN(value))
  const [r = 0, g = 0, b = 0] = values.map(value => value * scale)
  return Math.max(r, g, b) - Math.min(r, g, b) >= huedTextChroma
}
