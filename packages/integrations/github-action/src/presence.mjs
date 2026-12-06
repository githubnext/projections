// Whether a projection's subject exists at each side, for the Action's summary: dependency-free, as lib.mjs is.

const count = (number, one, many) => `${number} ${number === 1 ? one : many}`

/**
 * One extraction's presence, as `extractionPresence` in `@githubnext/projections-schemas` reads it (this script has no
 * dependencies, so it keeps its own copy, which the tests hold to the shared conformance corpus): a reported `presence`
 * wins; omitted, `present` when the extraction has items, `absent` when it has none and names missing inputs, else
 * `unknown`.
 */
export function extractionPresence(extraction) {
  const presence = extraction?.presence
  if (presence === 'present' || presence === 'absent') return presence
  if ((extraction?.entities?.length ?? 0) > 0 || (extraction?.relationships?.length ?? 0) > 0) return 'present'
  return (extraction?.missingInputs?.length ?? 0) > 0 ? 'absent' : 'unknown'
}

/**
 * What a comparison did to what its projection describes (`presenceChange` in `@githubnext/projections-schemas`):
 * `added`, `removed`, `absent` on both sides, `present` on both, or `unknown`.
 */
export function presenceChange(before, after) {
  const pair = `${extractionPresence(before)}/${extractionPresence(after)}`
  return (
    {'absent/present': 'added', 'present/absent': 'removed', 'absent/absent': 'absent', 'present/present': 'present'}[pair] ?? 'unknown'
  )
}

/** An extraction's size: `7 entities, 6 relationships`. */
export const extractionSize = extraction =>
  `${count(extraction?.entities?.length ?? 0, 'entity', 'entities')}, ${count(extraction?.relationships?.length ?? 0, 'relationship', 'relationships')}`

/**
 * A comparison's result when it added or removed what the projection describes, or it is absent at both revisions:
 * said once, with the size of the side that has it, rather than as that many added or removed changes. Undefined when
 * it is present throughout (or a side's presence is unknown), which `comparisonCounts` words.
 */
export function presenceResult(document) {
  const [before, after] = [document?.before?.extraction, document?.after?.extraction]
  const change = presenceChange(before, after)
  if (change === 'added') return `added in this pull request (${extractionSize(after)})`
  if (change === 'removed') return `removed in this pull request (${extractionSize(before)})`
  if (change === 'absent') return 'not at either revision'
  return undefined
}
