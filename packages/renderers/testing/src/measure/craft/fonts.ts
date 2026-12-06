// Text set in the wrong font: code in the UI font, or words in the monospace font (probe call `craft`, the `code-font`
// check). What counts as code and as words is `codeIn` and `readsAsProse`.
import {canvasContext, describe} from '../paint.js'
import {codeIn, readsAsProse, type CodeShape} from './code-text.js'
import {shown} from './shared.js'

/** One run of text in the wrong font: where it is, what it says, and what kind of code it looks like. */
export interface FontFinding {
  /** `code`: code set in the UI font; `prose`: words set in the monospace font. */
  kind: 'code' | 'prose'
  /** The run's unit (or, outside any unit, the element laying it out), as `describe` names it. */
  unit: string
  /** The code found (`code`), or the run's text, cut at 80 characters (`prose`). */
  text: string
  shape?: CodeShape
}

const unitSelector = '[data-projections-unit], [data-entity-id]'

/** Whether each computed font is monospace: narrow and wide glyphs measure the same in it (see `identifierFonts`). */
function monospaceTest(): (style: CSSStyleDeclaration) => boolean {
  const context = canvasContext()
  const known = new Map<string, boolean>()
  return style => {
    const family = style.fontFamily
    const cached = known.get(family)
    if (cached !== undefined) return cached
    let mono = /mono|menlo|consol|courier/iu.test(family)
    if (context) {
      context.font = `40px ${family}`
      mono = Math.abs(context.measureText('iiiiiiiiii').width - context.measureText('MMMMMMMMMM').width) <= 1
    }
    known.set(family, mono)
    return mono
  }
}

/**
 * The element a text node's line is laid out in: its nearest ancestor that isn't inline (an inline block, such as a
 * chip or a value list's item, is its own), or in SVG its `text`. The kit's `BreakableText` parts are inline: they
 * split one value at its break opportunities.
 */
function containerOf(element: Element): Element {
  const text = element.closest('text')
  if (text) return text
  for (let node: Element | null = element; node; node = node.parentElement) {
    if (node.matches('.pk-breakable, .pk-unbreakable, .pk-wbr')) continue
    const {display} = getComputedStyle(node)
    if (display !== 'inline' && display !== 'contents') return node
  }
  return element
}

/**
 * Whether text is a document's own, quoted as written: it keeps its spaces and line breaks (`pre`, or `white-space:
 * pre` or `pre-wrap`), as source listings and the lines of a text diff do.
 */
function verbatim(element: Element): boolean {
  if (element.closest('pre, textarea')) return true
  return /^(?:pre|break-spaces)/u.test(getComputedStyle(element).whiteSpace)
}

/**
 * Runs of text in the wrong font. A run is the text of consecutive text nodes laid out in one element in one font
 * (code or not), so code split by markup (`BreakableText`) reads whole. A run in the UI font that holds code (`codeIn`)
 * and one in the monospace font that reads as words (`readsAsProse`) are reported, once for each unit, kind and text.
 * A document's own text, quoted as written (`verbatim`), is left out: it is neither code nor words of the renderer's. Text only assistive technology hears, or that isn't painted, is left out.
 */
export function codeFonts(root: Element = document.body): FontFinding[] {
  const monospace = monospaceTest()
  const runs: {container: Element; mono: boolean; text: string}[] = []
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement
    const text = node.textContent ?? ''
    if (!parent || !text.trim() || parent.closest('script, style, title, desc')) continue
    if (!shown(parent)) continue
    const container = containerOf(parent)
    const mono = monospace(getComputedStyle(parent))
    const last = runs.at(-1)
    if (last?.container === container && last.mono === mono) last.text += text
    else runs.push({container, mono, text})
  }
  const found = new Map<string, FontFinding>()
  for (const {container, mono, text} of runs) {
    if (verbatim(container)) continue
    const unit = describe(container.closest(unitSelector) ?? container)
    if (mono) {
      if (!readsAsProse(text)) continue
      const words = text.replaceAll(/\s+/gu, ' ').trim()
      found.set(`prose|${unit}|${words}`, {kind: 'prose', unit, text: words.length > 80 ? `${words.slice(0, 79)}…` : words})
    } else {
      const code = codeIn(text)
      if (code) found.set(`code|${unit}|${code.text}`, {kind: 'code', unit, text: code.text, shape: code.shape})
    }
  }
  return [...found.values()]
}
