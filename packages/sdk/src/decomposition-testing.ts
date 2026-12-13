import {ExtractionSchema, JsonValue, SafeNumber} from '@githubnext/projections-schemas/typebox'
import type {Entity, Extraction, Relationship} from '@githubnext/projections-schemas'
import {Value} from 'typebox/value'
import {canonicalJson} from './decomposition.ts'
import {sortedItems} from './extractor/result.ts'

/** What a conformance run returns for the extension's own assertions. */
export interface Composition {
  readonly builtIn: Extraction
  readonly extraction: Extraction
  readonly added: readonly string[]
}

/** Fresh built-in and extended runs to compare for conformance. */
export interface ComposeOptions {
  /** Each callback must perform a fresh analysis and run. */
  readonly builtIn: () => Extraction | Promise<Extraction>
  readonly extend: () => Extraction | Promise<Extraction>
  /** A documented built-in-specific exception to exact preservation, if any. */
  readonly equivalent?: (before: Entity | Relationship, after: Entity | Relationship) => boolean
}

// The TypeBox source refers to these shared definitions through local JSON Schema references.
const schema = {...ExtractionSchema, $defs: {number: SafeNumber, json: JsonValue}}

function normalize(document: Extraction): Extraction {
  canonicalJson(document)
  if (!Value.Check(schema, document)) {
    const problem = [...Value.Errors(schema, document)][0]
    throw new Error(`Extraction is not well formed: ${problem?.instancePath ?? ''} ${problem?.message ?? 'invalid document'}`)
  }
  const normalized = structuredClone({...document, ...sortedItems(document.entities, document.relationships)})
  const ids = new Set(normalized.entities.map(entity => entity.id))
  for (const edge of normalized.relationships) {
    if (!ids.has(edge.from) || !ids.has(edge.to)) throw new Error(`Relationship ${edge.id} has an endpoint not drawn by the extraction`)
  }
  return normalized
}

/** Check additive preservation, determinism and extraction structure; return the extractions for assertions. */
export async function compose(options: ComposeOptions): Promise<Composition> {
  const builtIn = normalize(await options.builtIn())
  const extended = normalize(await options.extend())
  const repeated = normalize(await options.extend())
  if (builtIn.schema !== extended.schema) throw new Error('The extension changed the built-in schema')
  if (canonicalJson(extended) !== canonicalJson(repeated)) throw new Error('The extension is not deterministic')
  const compare = (before: Entity | Relationship, after: Entity | Relationship) =>
    canonicalJson(before) === canonicalJson(after) || options.equivalent?.(before, after) === true
  for (const [before, after] of [
    [builtIn.entities, extended.entities],
    [builtIn.relationships, extended.relationships],
  ] as const) {
    const byId = new Map(after.map(item => [item.id, item]))
    for (const item of before) {
      const found = byId.get(item.id)
      if (!found) throw new Error(`The extension lost built-in item ${item.id}`)
      if (!compare(item, found)) throw new Error(`The extension changed built-in item ${item.id}`)
    }
  }
  const existing = new Set([...builtIn.entities, ...builtIn.relationships].map(item => item.id))
  const added = [...extended.entities, ...extended.relationships]
    .map(item => item.id)
    .filter(id => !existing.has(id))
    .toSorted()
  return {builtIn, extraction: extended, added}
}
