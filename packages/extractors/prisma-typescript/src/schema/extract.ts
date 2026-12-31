// The Prisma 5–7 reader's default entry point: the definition's inputs parsed against `SCHEMA_OPTIONS`, then read and
// built.
import type {Pipeline} from '@githubnext/projections-sdk/extractor'
import type {Extraction} from '@githubnext/projections-sdk/schemas'
import type {SchemaEngine} from './engine.ts'
import {schemaOptions, type SchemaOptions} from './options.ts'
import {extractSchemaWith, schemaDefaults} from './pipeline.ts'
import type {SchemaAnalysis, SchemaRequest} from './read.ts'

/**
 * The Prisma 5–7 reader's default entry point: read the revision's schema with the project's Prisma and build its
 * extraction. A revision without schema files is absent. `compose` gets the definition's options, parsed once, and
 * returns the pipeline, the default build unless given. With `inputs.snapshot`, the extraction is that pre-exported
 * schema.
 */
export async function extractSchema(
  request: SchemaRequest,
  compose: (options: SchemaOptions) => Pipeline<SchemaAnalysis> = schemaDefaults,
  engine?: SchemaEngine,
): Promise<Extraction> {
  return extractSchemaWith(request, schemaOptions(request), compose, engine)
}
