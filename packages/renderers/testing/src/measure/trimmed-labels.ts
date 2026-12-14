// Text in a box trimmed to its capitals and baseline (`text-box`, the kit's `pk-label`), as the label probe measures it.
import type {Line} from './labels.js'
import {fontMetrics} from './font-metrics.js'
import {px} from './paint.js'
import {sameSize} from '../constants.js'

/** The nearest box around `element`, up to `surface`, that trims its text to its capitals and baseline (`text-box`). */
export function trimmedBox(element: HTMLElement, surface: HTMLElement): HTMLElement | undefined {
  for (let node: HTMLElement | null = element; node; node = node.parentElement) {
    const trim = getComputedStyle(node).getPropertyValue('text-box-trim')
    if (trim && trim !== 'none') return node
    if (node === surface) return undefined
  }
  return undefined
}

/**
 * A line of text in a trimmed box (the kit's `pk-label`) set smaller than the box's own font (a muted lead-in, or an
 * identifier a pixel smaller): it sits on the box's baseline, and the box centres the capitals of its own font, which
 * the line is measured by; its own capitals sit a fraction of a pixel lower, as every smaller run on a line does.
 */
export function inTrimmedBox(line: Line, box: HTMLElement | undefined, scale: number): Line {
  if (!box) return line
  const style = getComputedStyle(box)
  const size = px(style.fontSize)
  if (size <= line.size + sameSize) return {...line, trimmed: true}
  return {...line, capTop: line.baseline - fontMetrics(style).cap * scale, size, trimmed: true}
}
