import type {ExtractionDocument} from '@githubnext/projections-schemas'

/**
 * Whether a provenance that has its limitations in both forms says the same ones, in the same order, in each: its
 * entries' English is its strings, so a reader of either reads the same limitations (as the CLI checks).
 */
export function sameLimitations({limitations, limitationEntries}: ExtractionDocument['provenance']): boolean {
  if (!limitations || !limitationEntries) {
    return true
  } else {
    return (
      limitations.length === limitationEntries.length && limitationEntries.every((entry, index) => entry.message === limitations[index])
    )
  }
}
