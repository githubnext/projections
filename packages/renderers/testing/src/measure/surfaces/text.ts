// Surfaces text sits on, for the `unchecked-surfaces` check (probe call `surfaces`): which element paints the surface
// under a run of text, and whether it is a band across its unit.
import {colorAlpha, px} from '../paint.js'

/** How far, in CSS px, a band's sides may fall short of its unit's inner sides. */
const reach = 1.5

/** Whether an HTML element is a box painting a background. */
function paintsBackground(style: CSSStyleDeclaration): boolean {
  if (style.display === 'inline' || style.display === 'contents') return false
  return colorAlpha(style.backgroundColor) > 0.05 || style.backgroundImage !== 'none'
}

/** Whether an HTML element paints a surface its text sits on: a background, or an edge above or below it. */
function paintsSurface(element: HTMLElement): boolean {
  const style = getComputedStyle(element)
  if (style.display === 'inline' || style.display === 'contents') return false
  if (paintsBackground(style)) return true
  return (['top', 'bottom'] as const).some(
    side =>
      style.getPropertyValue(`border-${side}-style`) !== 'none' &&
      px(style.getPropertyValue(`border-${side}-width`)) > 0 &&
      colorAlpha(style.getPropertyValue(`border-${side}-color`)) > 0.05,
  )
}

/** The kit's change region (`changeMark`): the kit paints it, so it is no surface of the renderer's own. */
const changeRegion = '[data-change]'

/**
 * The nearest element painting a surface around `element`, below its unit (or `root`), or else the unit itself when
 * it is painted as a pill: a background of its own, not a row's rule. The kit's change regions are passed over.
 */
export function surfaceOf(element: Element, unit: Element | null, root: Element): HTMLElement | undefined {
  for (let node: Element | null = element; node && node !== root; node = node.parentElement) {
    if (!(node instanceof HTMLElement) || node.matches(changeRegion)) {
      if (node === unit) return undefined
      continue
    }
    if (node === unit) return paintsBackground(getComputedStyle(node)) ? node : undefined
    if (paintsSurface(node)) return node
  }
  return undefined
}

/** Whether a surface is as wide as its unit inside its borders, at its top or bottom. */
function spansUnit(surface: Element, unit: Element): boolean {
  const box = unit.getBoundingClientRect()
  const style = getComputedStyle(unit)
  const band = surface.getBoundingClientRect()
  const [left, right] = [box.left + px(style.borderLeftWidth), box.right - px(style.borderRightWidth)]
  const [top, bottom] = [box.top + px(style.borderTopWidth), box.bottom - px(style.borderBottomWidth)]
  const across = Math.abs(band.left - left) <= reach && Math.abs(band.right - right) <= reach
  return across && (Math.abs(band.top - top) <= reach || Math.abs(band.bottom - bottom) <= reach)
}

/** Whether a surface is one of a list's rows: beside a sibling of its kind (its tag and first class), as a band isn't. */
function listRow(surface: Element): boolean {
  const kind = surface.classList[0]
  if (kind === undefined || !surface.parentElement) return false
  return [...surface.parentElement.children].some(
    sibling => sibling !== surface && sibling.tagName === surface.tagName && sibling.classList[0] === kind,
  )
}

/**
 * Whether a surface is a band across its unit: as wide as the unit inside its borders, at its top or bottom, and not
 * one of a list's rows.
 */
export function bandAcross(surface: Element, unit: Element): boolean {
  return spansUnit(surface, unit) && !listRow(surface)
}
