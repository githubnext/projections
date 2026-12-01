// Shared scales at a comparison's endpoints: a scale taken over both revisions draws each revision's marks at one
// factor of the sizes an unchanged comparison of that revision draws them at.
import type {EntitySample} from '../../types.js'

type Mark = NonNullable<EntitySample['scaled']>[number]

/** One mark's size along one dimension, as drawn and as an unchanged comparison draws it. */
interface Extent {
  key: string
  shown: number
  reference: number
}

/** How far, in pixels, a size may stand from its scale's factor: the probe rounds sizes to half pixels. */
const tolerance = 1

/**
 * Failures where a sample's scaled marks (`data-projections-scale`) don't match an unchanged comparison's: a different
 * set of marks, or, per scale, a size that is neither the reference's nor the reference's times the one factor the
 * scale's largest changed size gives. `at` names the endpoint.
 */
export function scaleFailures(pairs: readonly {key: string; shown: Mark[]; reference: Mark[]}[], at: string): string[] {
  const failures: string[] = []
  const extents = new Map<string, Extent[]>()
  for (const {key, shown, reference} of pairs) {
    const names = (marks: Mark[]) => marks.map(mark => mark.scale).join(', ')
    if (names(shown) !== names(reference)) {
      failures.push(`At ${at}, "${key}" draws marks on scales [${names(shown)}] where an unchanged comparison draws [${names(reference)}].`)
      continue
    }
    shown.forEach((mark, index) => {
      const drawn = reference[index]
      if (!drawn) return
      const list = extents.get(mark.scale) ?? []
      for (const dimension of [0, 1] as const) list.push({key, shown: mark.size[dimension], reference: drawn.size[dimension]})
      extents.set(mark.scale, list)
    })
  }
  for (const [scale, list] of extents) {
    const changed = list.filter(extent => Math.abs(extent.shown - extent.reference) > tolerance && extent.reference >= 1)
    if (!changed.length) continue
    const widest = changed.reduce((found, extent) => (extent.reference > found.reference ? extent : found))
    const factor = widest.shown / widest.reference
    const off = list.find(
      extent => Math.abs(extent.shown - extent.reference) > tolerance && Math.abs(extent.shown - factor * extent.reference) > tolerance,
    )
    if (off) {
      failures.push(
        `At ${at}, "${off.key}" draws a mark on scale "${scale}" ${off.shown}px long where an unchanged comparison draws it ${off.reference}px, but the scale's other marks are ×${factor.toFixed(3)}: a shared scale changes every mark by one factor.`,
      )
    }
  }
  return failures
}
