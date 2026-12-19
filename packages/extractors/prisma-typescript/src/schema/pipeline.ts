import {Context, Pipeline, type Stage, type StageName} from '@githubnext/projections-sdk/extractor'
import type {Extraction} from '@githubnext/projections-sdk/schemas'
import {PRISMA, SCHEMA} from '../pipeline.ts'
import {RESERVED, type SchemaContext} from './items.ts'
import {addKeys} from './keys.ts'
import {addForeignKeys, addManyToMany} from './relations.ts'
import {addEnums, addTables} from './tables.ts'
import type {SchemaEngine} from './engine.ts'
import {read, schemaFiles, schemaOptions, type SchemaAnalysis, type SchemaOptions, type SchemaRequest} from './read.ts'

/** A named stage of the Prisma 5–7 reader's build. */
export type SchemaStage = Stage<SchemaAnalysis>

/** What the extraction always leaves out, listed in `metadata.limitations`. */
export const SCHEMA_LIMITATIONS: readonly string[] = [
  "The data model the project's own Prisma resolves from the schema, not a live database or migration history; no database connection is involved.",
  'Ignored (@ignore, @@ignore) and Unsupported fields are not columns, as Prisma leaves them out of its data model; composite types are not relational columns.',
  'Implicit many-to-many relations are relationships, not invented physical join tables.',
  'Evidence lines come from a scan of the schema files, since Prisma reports no source locations.',
]

const stage = (name: StageName, run: (context: SchemaContext) => void): SchemaStage => ({name, run})

/** The default build: the same named stages as the contract reader's, over the schema's data model. */
export function schemaDefaults(_options: SchemaOptions = {}): Pipeline<SchemaAnalysis> {
  return new Pipeline([
    stage(PRISMA.ENUMS, addEnums),
    stage(PRISMA.TABLES, addTables),
    stage(PRISMA.KEYS, addKeys),
    stage(PRISMA.FOREIGN_KEYS, addForeignKeys),
    stage(PRISMA.MANY_TO_MANY, addManyToMany),
  ])
}

/** Build the extraction of one schema with `pipeline`. */
export async function buildSchema(analysis: SchemaAnalysis, pipeline: Pipeline<SchemaAnalysis>): Promise<Extraction> {
  const context = new Context<SchemaAnalysis>(analysis, RESERVED)
  await pipeline.run(context)
  return {
    protocolVersion: 0,
    schema: SCHEMA,
    entities: context.graph.entities(),
    relationships: context.graph.relationships(),
    metadata: {
      framework: 'prisma',
      authority: `Prisma schema, as the project's Prisma ${analysis.prisma} resolves it`,
      sources: analysis.files.map(([file]) => file),
      limitations: [...SCHEMA_LIMITATIONS],
      ...context.metadata,
    },
  }
}

/**
 * The Prisma 5–7 reader's default entry point: read the revision's schema with the project's Prisma and build its
 * extraction. A revision without schema files is absent. `compose` gets the definition's options, parsed once, and
 * returns the pipeline, the default build unless given.
 */
export async function extractSchema(
  request: SchemaRequest,
  compose: (options: SchemaOptions) => Pipeline<SchemaAnalysis> = schemaDefaults,
  engine?: SchemaEngine,
): Promise<Extraction> {
  const options = schemaOptions(request)
  const selected = schemaFiles(request, options)
  if (!selected.files.length) {
    return {
      protocolVersion: 0,
      schema: SCHEMA,
      presence: 'absent',
      missingInputs: selected.missing,
      entities: [],
      relationships: [],
    }
  }
  const analysis = read(request, options, engine)
  if (analysis === undefined) throw new Error('The revision has no Prisma schema files')
  return buildSchema(analysis, compose(options))
}
