import {Context, Pipeline, type Data, type Stage, type StageName} from '@githubnext/projections-sdk/extractor'
import type {Extraction} from '@githubnext/projections-sdk/schemas'
import {PRISMA, SCHEMA} from '../pipeline.ts'
import {RESERVED, type SchemaContext} from './items.ts'
import {addKeys} from './keys.ts'
import {addForeignKeys, addManyToMany} from './relations.ts'
import {addEnums, addTables} from './tables.ts'
import type {SchemaEngine} from './engine.ts'
import type {SchemaOptions} from './options.ts'
import {readFiles, readSchemaFiles, schemaFiles, type SchemaAnalysis, type SchemaRequest} from './read.ts'
import {readSnapshot} from '../snapshot.ts'
import {annotationsOf} from './tags.ts'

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

/** The context's entities, with the data stages gave them (`annotate`, which `tags` uses). */
function annotated(context: Context<SchemaAnalysis>): Extraction['entities'] {
  const given = annotationsOf(context)
  return context.graph.entities().map(entity => {
    const data = given.get(entity.id)
    if (data === undefined) return entity
    const merged: Data = {...entity.data}
    for (const [key, value] of data) {
      if (Object.hasOwn(merged, key)) throw new Error(`${entity.id} already has data.${key}, which a stage gives it again`)
      // An own data property, whatever the key: `__proto__` is a JSON key like any other, not the prototype.
      Object.defineProperty(merged, key, {value, enumerable: true, writable: true, configurable: true})
    }
    return {...entity, data: merged}
  })
}

/** Build the extraction of one schema with `pipeline`. */
export async function buildSchema(analysis: SchemaAnalysis, pipeline: Pipeline<SchemaAnalysis>): Promise<Extraction> {
  const context = new Context<SchemaAnalysis>(analysis, RESERVED)
  await pipeline.run(context)
  return {
    protocolVersion: 0,
    schema: SCHEMA,
    entities: annotated(context),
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
 * `extraction`, with the schema files the definition names that the revision lacks (`schemaFiles`' `missing`) among its
 * missing inputs, when some named ones were read: as the built-in reports them.
 */
export function withMissing(extraction: Extraction, options: SchemaOptions, missing: readonly string[]): Extraction {
  if ((options.schema === undefined && options.schemas === undefined) || !missing.length) return extraction
  return {...extraction, missingInputs: [...new Set([...(extraction.missingInputs ?? []), ...missing])]}
}

/** An absent extraction: the revision has none of the schema files `missing` names. */
export function absentSchema(missing: readonly string[]): Extraction {
  return {protocolVersion: 0, schema: SCHEMA, presence: 'absent', missingInputs: [...missing], entities: [], relationships: []}
}

/**
 * Read the revision's schema with the project's Prisma (or the snapshot `options.snapshot` names) and build its
 * extraction with `compose(options)`. `options` are the definition's inputs, parsed (`schemaOptions`); `extractSchema`
 * parses them first. A revision without schema files is absent.
 */
export async function extractSchemaWith(
  request: SchemaRequest,
  options: SchemaOptions,
  compose: (options: SchemaOptions) => Pipeline<SchemaAnalysis> = schemaDefaults,
  engine?: SchemaEngine,
): Promise<Extraction> {
  const pipeline = compose(options)
  if (options.snapshot !== undefined) return readSnapshot(request, options.snapshot)
  const selected = schemaFiles(request, options)
  if (!selected.files.length) return absentSchema(selected.missing)
  const analysis = readFiles(request, readSchemaFiles(request, options), engine)
  if (analysis === undefined) throw new Error('The revision has no Prisma schema files')
  return withMissing(await buildSchema(analysis, pipeline), options, selected.missing)
}
