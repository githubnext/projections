/**
 * A renderer bundle's faces of the token set's own families, set apart from the rest of its stylesheet so a page that
 * draws in the viewer's fonts drops them whole (decision 0233).
 */
import postcss, {type AtRule} from 'postcss'

/** The token set's own families, which the SDK's `fonts.css` declares a face of each (the kit's `base.css` imports it). */
const bundledFamilies = new Set(['Projector Sans', 'Projector Mono'])
/**
 * The element a bundle holds the faces of `bundledFamilies` in, apart from the rest of its stylesheet and before any
 * script, so a page that draws in the viewer's fonts (a pull request artifact, decision 0233) drops exactly that element
 * and reads no CSS. The CLI names it too (`packages/cli/src/html_export/fonts.rs`).
 */
export const fontsElement = '<style data-projections-fonts>'

/** The family an `@font-face` rule declares, unquoted. */
function faceFamily(face: AtRule): string {
  const family = face.nodes?.find(node => node.type === 'decl' && node.prop === 'font-family')
  return family?.type === 'decl' ? family.value.replaceAll(/^["']|["']$/gu, '') : ''
}

/**
 * A bundle's stylesheet `css` as two: its faces of `bundledFamilies`, and the rest. Only a stylesheet with exactly one
 * face of each, unconditional (at the top level) as `fonts.css` declares them, is split; any other (one under
 * `@media`, a face of them an author wrote too) is written whole, so it keeps its fonts everywhere and saves a pull
 * request artifact no bytes.
 */
export function bundledFaces(css: string): {faces: string; rest: string} {
  const root = postcss.parse(css)
  const faces: AtRule[] = []
  root.walkAtRules('font-face', face => {
    if (bundledFamilies.has(faceFamily(face))) faces.push(face)
  })
  const families = new Set(faces.map(faceFamily))
  const exact = faces.length === bundledFamilies.size && families.size === faces.length && faces.every(face => face.parent === root)
  if (!exact) return {faces: '', rest: css}
  const text = faces.map(face => face.toString()).join('')
  for (const face of faces) face.remove()
  return {faces: text, rest: root.toString()}
}
