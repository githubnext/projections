import {validateComparisonDocument, validateExtractionDocument, type SchemaValidator} from './validators.js'
import {ArtifactError, loadEnvelopedArtifact, type ArtifactDocument, type ArtifactEnvelope, type LoadArtifactOptions} from './load.js'

export {ArtifactError, loadWrittenArtifact, maxArtifactBytes} from './load.js'
export type {ArtifactComparisons, ArtifactDocument, ArtifactRules, ArtifactRulesRuntime, LoadArtifactOptions} from './load.js'

/** `validate`'s check, throwing an `ArtifactError` at the first place the value doesn't fit its schema. */
function schema<T>(validate: SchemaValidator<T>) {
  return (value: unknown): void => {
    if (validate(value)) return
    const issue = validate.errors?.[0]
    throw new ArtifactError(
      'ARTIFACT_SCHEMA',
      issue?.instanceLocation.replace(/^#/u, '') ?? '',
      `Invalid artifact envelope (${issue?.keywordLocation ?? 'schema mismatch'})`,
    )
  }
}

/** Each format's envelope, checked against its JSON Schema by the generated validators. */
const schemas: ArtifactEnvelope = {extraction: schema(validateExtractionDocument), comparison: schema(validateComparisonDocument)}

/**
 * Loads and verifies a saved extraction or comparison. A comparison made by a
 * custom comparator is rerun with `rules`: the comparator file its definition
 * names, which must have the comparison's comparator digest, and a runtime to
 * rerun it. Without them, or when another build's default comparator made it,
 * its changes are checked against both extractions and it is kept as saved.
 *
 * Verification is not authentication: evidence and provenance remain claims.
 *
 * @param json - The raw artifact JSON text, at most `maxArtifactBytes` of UTF-8.
 * @returns The verified artifact, with each extraction normalized.
 * @throws `ArtifactError` when the artifact fails a check, and `EngineError` when the engine rejects its JSON or an
 *   extraction.
 *
 * @example
 * ```ts
 * import {loadArtifact} from '@githubnext/projections-engine/artifacts'
 * import {createWasmEngine} from '@githubnext/projections-engine/browser'
 *
 * const artifact = await loadArtifact(await file.text(), {engine: await createWasmEngine()})
 * if (artifact.format === 'projections.comparison') show(artifact.comparison)
 * ```
 */
export function loadArtifact(json: string, options: LoadArtifactOptions): Promise<ArtifactDocument> {
  return loadEnvelopedArtifact(json, options, schemas)
}
