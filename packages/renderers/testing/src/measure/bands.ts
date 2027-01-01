// Rows and bands edged above or below, whose text of several lines keeps room from their lines (probe call `insets`).
import {colorAlpha, px, visible} from './paint.js'
import {hardEdgeAlpha} from '../constants.js'

/** Whether a color is unseen: too faint to draw an edge or fill (`hardEdgeAlpha`). */
export const transparent = (color: string) => colorAlpha(color) <= hardEdgeAlpha

/** Whether a box paints a surface of its own: a background color or image. */
export const paints = (style: CSSStyleDeclaration) => !transparent(style.backgroundColor) || style.backgroundImage !== 'none'

/**
 * Whether an element is a band drawn as one: a row (`role="row"`, `tr`) or band surface (`data-projections-surface`
 * `band`) that paints a surface and draws a line above or below it, as a table's header and rows do; the other may be
 * drawn by the frame around it (a table's top line), and its sides by what it holds, so its top and bottom are its
 * edges, each as wide as its own line there, if any. A marked row (`data-change`) is one too; a change region edged all
 * round is measured as a region instead (`flushText`).
 */
export function bandOf(element: Element): {top: number; bottom: number} | undefined {
  if (element instanceof SVGElement) return undefined
  const style = getComputedStyle(element)
  if (style.display.startsWith('inline') || !paints(style)) return undefined
  const line = (side: string) =>
    style.getPropertyValue(`border-${side}-style`) !== 'none' && !transparent(style.getPropertyValue(`border-${side}-color`))
      ? px(style.getPropertyValue(`border-${side}-width`))
      : 0
  const [top, bottom] = [line('top'), line('bottom')]
  return top > 0 || bottom > 0 ? {top, bottom} : undefined
}

/** Rows and bands, by the marks `bandOf` reads. */
export const bandMarks = '[role="row"], tr, [data-projections-surface="band"]'

/**
 * Whether a label's words run onto several lines: label-centering measures a label on one line, centred in its height,
 * and leaves a wrapped one, whose first and last lines are this check's to keep from the edges around it.
 */
export function wraps(element: Element): boolean {
  const range = document.createRange()
  range.selectNodeContents(element)
  const tops = new Set([...range.getClientRects()].filter(rect => rect.width > 0 && rect.height > 0).map(rect => Math.round(rect.top)))
  return tops.size > 1
}

/** The visible rows and bands under `root` (`bandOf`), each with its edges. */
export function bandsIn(root: Element): Map<Element, {top: number; bottom: number}> {
  const bands = new Map<Element, {top: number; bottom: number}>()
  for (const element of root.querySelectorAll(bandMarks)) {
    const edges = bandOf(element)
    if (edges && visible(element)) bands.set(element, edges)
  }
  return bands
}

/** Whether a line of text is drawn across a band: inside it, or over its line, which is what a band's room measures. */
export function acrossBand(line: {top: number; bottom: number}, box: DOMRect): boolean {
  return line.bottom > box.top && line.top < box.bottom
}
