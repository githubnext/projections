// An element's layout size, fractional: `offsetWidth` and `offsetHeight` round it to whole pixels.

/** One side of a border box, from its computed `size` and the padding and border widths along it. */
function borderBox(size: string, edges: readonly string[], boxSizing: string): number {
  const content = Number.parseFloat(size)
  if (boxSizing === 'border-box') return content
  return edges.reduce((sum, edge) => sum + Number.parseFloat(edge), content)
}

/**
 * An element's layout size (its border box), unscaled and fractional, as its style computes it; its rounded
 * `offsetWidth` and `offsetHeight` where the style doesn't say (an inline element's `auto`).
 */
export function layoutSize(element: HTMLElement): {width: number; height: number} {
  const style = getComputedStyle(element)
  const width = borderBox(
    style.width,
    [style.paddingLeft, style.paddingRight, style.borderLeftWidth, style.borderRightWidth],
    style.boxSizing,
  )
  const height = borderBox(
    style.height,
    [style.paddingTop, style.paddingBottom, style.borderTopWidth, style.borderBottomWidth],
    style.boxSizing,
  )
  return {
    width: Number.isFinite(width) ? width : element.offsetWidth,
    height: Number.isFinite(height) ? height : element.offsetHeight,
  }
}
