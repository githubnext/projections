// Whether a saved extraction's digest holds for it, including one saved before the engine escaped reserved forms in it.
import {reservedFormNames, reservedFormsField, type ExtractionDocument, type ProjectionEngine} from '@githubnext/projections-schemas'

/**
 * Whether a document's digest is its extraction's: `digest`, the normalized extraction's, or its extraction's as it was
 * saved, before the engine escaped reserved forms it doesn't declare ("Reserved forms" in the extractions contract). An
 * extraction saved by an earlier release can hold a literal `{"exactNumber": …}` the engine now escapes, which changes
 * its digest though its content is intact. Read as declaring them, nothing is escaped, so the saved digest is checked
 * against exactly what was saved; the document then keeps the escaped extraction and its digest.
 */
export async function digestHolds(document: ExtractionDocument, digest: string, engine: ProjectionEngine): Promise<boolean> {
  if (digest === document.digest) return true
  if (document.extraction[reservedFormsField] !== undefined) return false
  const declared = {...document.extraction, [reservedFormsField]: [...reservedFormNames]}
  return (await engine.canonicalize(declared)).digest === document.digest
}
