// A font's ascent and cap height as this engine lays them out, measured once per font.

const fonts = new Map<string, {ascent: number; cap: number}>()

/**
 * How far a font's baseline lies under the top of a text fragment's box, and its cap height, as this engine lays them
 * out: measured once per font on a hidden line of its own, with an empty inline block on the baseline and one a `cap`
 * tall (the capitals' height `text-box` trims to). Canvas metrics can't say: WebKit rounds them, but not its layout,
 * and a glyph's ink differs between engines.
 */
export function fontMetrics(style: CSSStyleDeclaration): {ascent: number; cap: number} {
  const properties = ['font-style', 'font-weight', 'font-stretch', 'font-size', 'font-family']
  const font = properties.map(property => style.getPropertyValue(property)).join('|')
  const known = fonts.get(font)
  if (known) return known
  const line = document.createElement('div')
  line.style.cssText = 'position: absolute; top: 0; left: -10000px; visibility: hidden; white-space: nowrap; line-height: normal'
  for (const property of properties) line.style.setProperty(property, style.getPropertyValue(property))
  const text = document.createTextNode('H')
  const baseline = document.createElement('span')
  baseline.style.cssText = 'display: inline-block; width: 0; height: 0'
  const cap = document.createElement('span')
  cap.style.cssText = 'display: inline-block; width: 0; height: 1cap'
  line.append(text, baseline, cap)
  document.body.append(line)
  const range = document.createRange()
  range.selectNodeContents(text)
  const metrics = {
    ascent: baseline.getBoundingClientRect().bottom - range.getBoundingClientRect().top,
    cap: cap.getBoundingClientRect().height,
  }
  line.remove()
  fonts.set(font, metrics)
  return metrics
}
