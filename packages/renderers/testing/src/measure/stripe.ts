// A striped item's surface, which follows its place in its list rather than the item (`data-projections-stripe`).
import {canvasContext, colorAlpha, normalizeColors} from './colors.js'

/** The theme's surfaces a striped row may stand on: the raised surface, or the stripe's subtle canvas. */
const stripeSurfaceTokens = ['--projections-color-surface-raised', '--projections-color-bg-subtle']

/**
 * A striped row's own surface when it is neutral: transparent (a declaration on its parent's surface) or one of the
 * theme's stripe surfaces. Any other fill (a change's tint) isn't the stripe, so comparisons still see it.
 */
function stripeSurface(element: Element): string | undefined {
  const style = getComputedStyle(element)
  const background = normalizeColors(style.backgroundColor)
  if (colorAlpha(background) === 0) return background
  const context = canvasContext()
  if (!context) return undefined
  for (const token of stripeSurfaceTokens) {
    // An unset or invalid theme color leaves the canvas fill alone.
    context.fillStyle = 'transparent'
    context.fillStyle = style.getPropertyValue(token).trim()
    if (normalizeColors(context.fillStyle) === background) return background
  }
  return undefined
}

/**
 * Whether a part of `element` paints its stripe, read across revisions: a striped item's neutral surface follows its
 * place in its list, which differs between views of one revision, so it reads as the stripe on the item and wherever a
 * part paints the same surface (a frozen cell over it).
 */
export function stripeReading(element: Element, acrossRevisions: boolean): (node: Element, property: string, value: string) => boolean {
  const stripe = acrossRevisions && element.hasAttribute('data-projections-stripe') ? stripeSurface(element) : undefined
  if (stripe === undefined) return () => false
  return (node, property, value) => property === 'background-color' && value === stripe && (node === element || colorAlpha(value) > 0)
}
