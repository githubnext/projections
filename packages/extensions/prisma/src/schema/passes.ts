import {Flow, Passes, type Pass} from '@githubnext/projections-sdk/decomposition'
import type {Extraction} from '@githubnext/projections-sdk/schemas'
import {PASS_ENUMS, PASS_FOREIGN_KEYS, PASS_KEYS, PASS_MANY_TO_MANY, PASS_TABLES, SCHEMA} from '../passes.ts'
import {RESERVED, type SchemaFlow} from './items.ts'
import {addKeys} from './keys.ts'
import {addForeignKeys, addManyToMany} from './relations.ts'
import {addEnums, addTables} from './tables.ts'
import type {SchemaEngine} from './engine.ts'
import {read, schemaFiles, type SchemaAnalysis, type SchemaContext} from './read.ts'

/** A named step of the Prisma 5–7 reader's build. */
export type SchemaPass = Pass<SchemaAnalysis>

/** What the extraction always leaves out, listed in `metadata.limitations`. */
export const SCHEMA_LIMITATIONS: readonly string[] = [
  "The data model the project's own Prisma resolves from the schema, not a live database or migration history; no database connection is involved.",
  'Ignored (@ignore, @@ignore) and Unsupported fields are not columns, as Prisma leaves them out of its data model; composite types are not relational columns.',
  'Implicit many-to-many relations are relationships, not invented physical join tables.',
  'Evidence lines come from a scan of the schema files, since Prisma reports no source locations.',
]

const pass = (name: string, run: (flow: SchemaFlow) => void): SchemaPass => ({name, run})

/** The default build: the same named passes as the contract reader's, over the schema's data model. */
export function schemaDefaults(): Passes<SchemaAnalysis> {
  return new Passes([
    pass(PASS_ENUMS, addEnums),
    pass(PASS_TABLES, addTables),
    pass(PASS_KEYS, addKeys),
    pass(PASS_FOREIGN_KEYS, addForeignKeys),
    pass(PASS_MANY_TO_MANY, addManyToMany),
  ])
}

/** Build the extraction of one schema with `passes`. */
export async function buildSchema(analysis: SchemaAnalysis, passes: Passes<SchemaAnalysis>): Promise<Extraction> {
  const flow = new Flow<SchemaAnalysis>(analysis, RESERVED)
  await passes.run(flow)
  return {
    protocolVersion: 0,
    schema: SCHEMA,
    entities: flow.graph.entities(),
    relationships: flow.graph.relationships(),
    metadata: {
      framework: 'prisma',
      authority: `Prisma schema, as the project's Prisma ${analysis.prisma} resolves it`,
      sources: analysis.files.map(([file]) => file),
      limitations: [...SCHEMA_LIMITATIONS],
      ...flow.metadata,
    },
  }
}

/**
 * The Prisma 5–7 reader's default entry point: read the revision's schema with the project's Prisma and build its
 * extraction. A revision without schema files is absent. `compose` returns the passes, the default build unless given.
 */
export async function extractSchema(
  context: SchemaContext,
  compose: () => Passes<SchemaAnalysis> = schemaDefaults,
  engine?: SchemaEngine,
): Promise<Extraction> {
  if (!schemaFiles(context).files.length) {
    return {
      protocolVersion: 0,
      schema: SCHEMA,
      presence: 'absent',
      missingInputs: schemaFiles(context).missing,
      entities: [],
      relationships: [],
    }
  }
  const analysis = read(context, engine)
  if (analysis === undefined) throw new Error('The revision has no Prisma schema files')
  return buildSchema(analysis, compose())
}
