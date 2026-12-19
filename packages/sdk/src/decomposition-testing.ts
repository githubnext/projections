import {ExtractionSchema, JsonValue, SafeNumber} from '@githubnext/projections-schemas/typebox'
import type {Entity, Extraction, Relationship} from '@githubnext/projections-schemas'
import {Value} from 'typebox/value'
import {canonicalJson} from './decomposition.ts'
import {say} from './extractor/messages.ts'
import {MAX_EXTRACTION_DEPTH} from './decomposition/constants.ts'
import {sortedItems} from './extractor/result.ts'
import {withFreshSubject} from './extractor/subject.ts'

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

function checkDepth(value: unknown, depth = 0): void {
  if (depth > MAX_EXTRACTION_DEPTH) throw new RangeError(`Extraction JSON nesting exceeds ${MAX_EXTRACTION_DEPTH} levels`)
  if (typeof value !== 'object' || value === null) return
  for (const child of Object.values(value)) checkDepth(child, depth + 1)
}

function checkIdentities(document: Extraction): void {
  const ids = new Set([...document.entities, ...document.relationships].map(item => item.id))
  const claims = new Map<string, 'entities' | 'relationships'>()
  for (const collection of ['entities', 'relationships'] as const) {
    for (const item of document[collection]) {
      for (const previous of item.previousIds ?? []) {
        const claimed = claims.get(previous)
        if (ids.has(previous) || (claimed !== undefined && claimed !== collection)) {
          throw new Error(say('extensionAmbiguousPreviousId', {id: JSON.stringify(previous)}))
        }
        claims.set(previous, collection)
      }
    }
  }
}

function normalize(document: Extraction): Extraction {
  canonicalJson(document)
  checkDepth(document)
  if (!Value.Check(schema, document)) {
    const problem = [...Value.Errors(schema, document)][0]
    throw new Error(`Extraction is not well formed: ${problem?.instancePath ?? ''} ${problem?.message ?? 'invalid document'}`)
  }
  const normalized = structuredClone({...document, ...sortedItems(document.entities, document.relationships)})
  checkIdentities(normalized)
  const ids = new Set(normalized.entities.map(entity => entity.id))
  for (const edge of normalized.relationships) {
    if (!ids.has(edge.from) || !ids.has(edge.to)) throw new Error(`Relationship ${edge.id} has an endpoint not drawn by the extraction`)
  }
  return normalized
}

/** Check additive preservation, determinism and extraction structure; return the extractions for assertions. */
export async function compose(options: ComposeOptions): Promise<Composition> {
  // Checked and copied before the extension runs, which could change what the built-in's run shares with it.
  const builtIn = normalize(await withFreshSubject(options.builtIn))
  const drawnByExtension = await withFreshSubject(options.extend)
  if (builtIn.schema !== drawnByExtension.schema) throw new Error(say('extensionChangedSchema'))
  const extended = normalize(drawnByExtension)
  const repeated = normalize(await withFreshSubject(options.extend))
  if (canonicalJson(extended) !== canonicalJson(repeated)) throw new Error(say('extensionNotDeterministic'))
  const compare = (before: Entity | Relationship, after: Entity | Relationship) =>
    canonicalJson(before) === canonicalJson(after) || options.equivalent?.(structuredClone(before), structuredClone(after)) === true
  for (const [before, after] of [
    [builtIn.entities, extended.entities],
    [builtIn.relationships, extended.relationships],
  ] as const) {
    const byId = new Map(after.map(item => [item.id, item]))
    for (const item of before) {
      const found = byId.get(item.id)
      if (!found) throw new Error(say('extensionLostItem', {id: item.id}))
      if (!compare(item, found)) throw new Error(say('extensionChangedItem', {id: item.id}))
    }
  }
  const existing = new Set([...builtIn.entities, ...builtIn.relationships].map(item => item.id))
  const added = [...extended.entities, ...extended.relationships]
    .map(item => item.id)
    .filter(id => !existing.has(id))
    .toSorted()
  return {builtIn, extraction: extended, added}
}
