import {dataRules, type DataRule} from './domains.js'
import type {Extraction} from './index.js'

/** An item's kind: what decides which presentation fields apply to it. */
interface Kinded {
  kind: string
}

/**
 * Which `data` fields a comparison never counts as changed (decision 0052): those that only show facts the item holds
 * elsewhere. Read them like any data; just don't report a difference in one as a change.
 */
export interface PresentationFields {
  /**
   * The presentation fields of one matched pair of `collection`: those the schema's data rules mark for either
   * version, and those both extractions' `presentation` lists declare for it. An item on one side only has none: its
   * addition or removal is the change.
   */
  of: (collection: 'entities' | 'relationships', before: Kinded | undefined, after: Kinded | undefined) => ReadonlySet<string>
}

const rules = dataRules as readonly DataRule[]

/** The fields the schema marks for an item of one extraction (its vocabularies declared). */
function marked(extraction: Extraction, collection: string, item: Kinded): string[] {
  return rules
    .filter(
      rule =>
        rule.schema === extraction.schema &&
        (rule.vocabulary === undefined || (extraction.vocabularies ?? []).includes(rule.vocabulary)) &&
        rule.collection === collection &&
        (rule.kinds === undefined || rule.kinds.includes(item.kind)),
    )
    .flatMap(rule => Object.entries(rule.fields).flatMap(([name, field]) => (field.presentation ? [name] : [])))
}

/** The fields an extraction declares for an item. */
function declared(extraction: Extraction, collection: string, item: Kinded): string[] {
  return (extraction.presentation ?? [])
    .filter(
      declaration =>
        (declaration.collection ?? 'entities') === collection && (declaration.kinds === undefined || declaration.kinds.includes(item.kind)),
    )
    .map(declaration => declaration.field)
}

/**
 * The presentation fields of a comparison's two extractions (`before` and `after`; the same one twice for a single
 * extraction), by the Engine's rule: a schema's marked fields apply on their own, an extraction's declared field only
 * when both sides declare it.
 */
export function presentationFields(sides: {before: Extraction; after: Extraction}): PresentationFields {
  return {
    of(collection, before, after) {
      const fields = new Set<string>()
      if (!before || !after) return fields
      for (const field of [...marked(sides.before, collection, before), ...marked(sides.after, collection, after)]) fields.add(field)
      const declaredBefore = new Set(declared(sides.before, collection, before))
      for (const field of declared(sides.after, collection, after)) if (declaredBefore.has(field)) fields.add(field)
      return fields
    },
  }
}
