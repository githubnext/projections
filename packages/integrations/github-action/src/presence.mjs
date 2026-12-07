// Whether a projection's subject exists at the projected commit, for the Action's summary: dependency-free, as lib.mjs is.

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

/** An extraction's size: `7 entities, 6 relationships`. */
export const extractionSize = extraction =>
  `${count(extraction?.entities?.length ?? 0, 'entity', 'entities')}, ${count(extraction?.relationships?.length ?? 0, 'relationship', 'relationships')}`
