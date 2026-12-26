import type {DigestedExtraction, ProjectionEngine} from '@githubnext/projections-schemas'
import {EngineError} from '../transport.js'

/** Whether the engine said it has no such operation: an engine built before the operation was added. */
const unsupported = (error: unknown) => error instanceof EngineError && error.diagnostics[0]?.code === 'unsupported-operation'

/**
 * An extraction normalized, with its digest: one `engine.digest` request, or `normalize` and then `canonicalize` with
 * an engine from before it (one without the method, or whose executable doesn't know the operation).
 */
export async function digested(engine: ProjectionEngine, value: unknown): Promise<DigestedExtraction> {
  if (engine.digest) {
    try {
      return await engine.digest(value)
    } catch (error) {
      if (!unsupported(error)) throw error
    }
  }
  const extraction = await engine.normalize(value)
  return {extraction, digest: (await engine.canonicalize(extraction)).digest}
}
