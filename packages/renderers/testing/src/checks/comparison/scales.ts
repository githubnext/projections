// Shared scales at a comparison's endpoints: a scale taken over both revisions draws each revision's marks at one
// factor of the sizes an unchanged comparison of that revision draws them at.
import type {EntitySample} from '../../types.js'
import {factorDecimals} from '../../constants.js'

type Mark = NonNullable<EntitySample['across']>['scaled'][number]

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
      if (mark.lengths.length !== drawn.lengths.length) {
        failures.push(
          `At ${at}, "${key}" draws a mark on scale "${mark.scale}" with ${mark.lengths.length} lengths where an unchanged comparison draws ${drawn.lengths.length}.`,
        )
        return
      }
      const list = extents.get(mark.scale) ?? []
      const sizes = [...mark.size, ...mark.lengths]
      const references = [...drawn.size, ...drawn.lengths]
      sizes.forEach((size, place) => {
        list.push({key, shown: size, reference: references[place] ?? 0})
      })
      extents.set(mark.scale, list)
    })
  }
  for (const [scale, list] of extents) {
    // A factor never makes something of nothing: a mark an unchanged comparison draws empty stays empty.
    const grown = list.find(extent => extent.reference < 1 && extent.shown - extent.reference > tolerance)
    if (grown) {
      failures.push(
        `At ${at}, "${grown.key}" draws a mark on scale "${scale}" ${grown.shown}px long where an unchanged comparison draws it ${grown.reference}px: no one factor makes something of nothing.`,
      )
      continue
    }
    const changed = list.filter(extent => Math.abs(extent.shown - extent.reference) > tolerance && extent.reference >= 1)
    if (!changed.length) continue
    const widest = changed.reduce((found, extent) => (extent.reference > found.reference ? extent : found))
    const factor = widest.shown / widest.reference
    const off = list.find(
      extent => Math.abs(extent.shown - extent.reference) > tolerance && Math.abs(extent.shown - factor * extent.reference) > tolerance,
    )
    if (off) {
      failures.push(
        `At ${at}, "${off.key}" draws a mark on scale "${scale}" ${off.shown}px long where an unchanged comparison draws it ${off.reference}px, but the scale's other marks are ×${factor.toFixed(factorDecimals)}: a shared scale changes every mark by one factor.`,
      )
    }
  }
  return failures
}
