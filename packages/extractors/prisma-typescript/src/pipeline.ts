import {Context, Pipeline, stageNames, type Stage, type StageName} from '@githubnext/projections-sdk/extractor'
import type {Extraction as Document} from '@githubnext/projections-sdk/schemas'
import {RESERVED, type Analysis, type ContractContext} from './items.ts'
import {addKeys} from './keys.ts'
import {addForeignKeys, addManyToMany} from './relations.ts'
import {addEnums, addTables} from './tables.ts'

import type {ContractJson} from './contract.ts'
import type {Options} from './options.ts'
import {read, type ContractRequest} from './read.ts'
import {readSnapshot} from './snapshot.ts'

/** A named stage of the package's build. */
export type ContractStage = Stage<Analysis>

/** The package's stage names, each `prisma/` and the stage's own name. Both readers' default builds use them. */
export const PRISMA = stageNames('prisma', {
  /** Adds each enum: database enum types and value sets. */
  ENUMS: 'enums',
  /** Adds each table and its columns. A stage that reads every column goes after it. */
  TABLES: 'tables',
  /** Adds each primary key, unique constraint and index. */
  KEYS: 'keys',
  /** Adds each foreign key. */
  FOREIGN_KEYS: 'foreign-keys',
  /** Adds each many-to-many relation between two tables. */
  MANY_TO_MANY: 'many-to-many',
  /** Draws documentation tags as data (the Prisma 5–7 reader's `tags()`); not in a default build. */
  TAGS: 'tags',
})

/** The extraction's schema. */
export const SCHEMA = 'database/v0'

/** What the extraction always leaves out, listed in `metadata.limitations`. */
export const LIMITATIONS: readonly string[] = [
  "Prisma 8's contract (contract.json), not a live database or migration history; no database connection is involved.",
  'The contract records no source locations, so evidence names the contract file without a line.',
  'Columns read as the database stores them (int4, varchar(160)); the contract records no Prisma scalar type names or native type attributes.',
  'A join table is a table, as the database has it; documentation comments are not in the contract.',
]

const stage = (name: StageName, run: (context: ContractContext) => void): ContractStage => ({name, run})

/** The enums stage, `PRISMA.ENUMS`: `addEnums`. */
export function enumsStage(): ContractStage {
  return stage(PRISMA.ENUMS, addEnums)
}

/** The tables stage, `PRISMA.TABLES`: `addTables`. */
export function tablesStage(): ContractStage {
  return stage(PRISMA.TABLES, addTables)
}

/** The keys stage, `PRISMA.KEYS`: `addKeys`. */
export function keysStage(): ContractStage {
  return stage(PRISMA.KEYS, addKeys)
}

/** The foreign keys stage, `PRISMA.FOREIGN_KEYS`: `addForeignKeys`. */
export function foreignKeysStage(): ContractStage {
  return stage(PRISMA.FOREIGN_KEYS, addForeignKeys)
}

/** The many-to-many stage, `PRISMA.MANY_TO_MANY`: `addManyToMany`. */
export function manyToManyStage(): ContractStage {
  return stage(PRISMA.MANY_TO_MANY, addManyToMany)
}

/**
 * The default build: the package's stages in order, each made by its factory. The options (`read.ts` parses the
 * definition's inputs into them once, before the build) choose the contract to read; no stage takes a part of them yet.
 */
export function defaults(_options: Options = {}): Pipeline<Analysis> {
  return new Pipeline([enumsStage(), tablesStage(), keysStage(), foreignKeysStage(), manyToManyStage()])
}

/** An extraction of `database/v0`, as the runner reads it. */
export type Extraction = Document

/** Build the extraction of one contract with `pipeline`. */
export async function build(analysis: Analysis, pipeline: Pipeline<Analysis>): Promise<Extraction> {
  const context = new Context<Analysis>(analysis, RESERVED)
  await pipeline.run(context)
  const {contract, source, emitted} = analysis
  const metadata: Record<string, ContractJson> = {
    framework: 'prisma',
    authority: emitted
      ? `Prisma 8 contract (formatVersion ${contract.formatVersion}), emitted by the project's own Prisma`
      : `Prisma 8 contract (formatVersion ${contract.formatVersion}), as Prisma emitted it`,
    sources: [source],
    target: contract.target,
    ...(contract.storage.storageHash === undefined ? {} : {storageHash: contract.storage.storageHash}),
    limitations: [...LIMITATIONS],
    ...(context.metadata as Record<string, ContractJson>),
  }
  return {protocolVersion: 0, schema: SCHEMA, entities: context.graph.entities(), relationships: context.graph.relationships(), metadata}
}

/** An absent extraction: the revision has no contract (one from before the project adopted Prisma 8). */
export function absent(options: Options): Extraction {
  const missing = options.contract ?? '**/contract.json'
  return {protocolVersion: 0, schema: SCHEMA, presence: 'absent', missingInputs: [missing], entities: [], relationships: []}
}

/**
 * Read the revision's contract (or the snapshot `options.snapshot` names) and build its extraction with
 * `compose(options)`. `options` are the definition's inputs, parsed (`contractOptions`); `extract` parses them first.
 */
export async function extractWith(
  request: ContractRequest,
  options: Options,
  compose: (options: Options) => Pipeline<Analysis> = defaults,
): Promise<Extraction> {
  const pipeline = compose(options)
  if (options.snapshot !== undefined) return readSnapshot(request, options.snapshot)
  const analysis = read(request, options)
  if (analysis === undefined) return absent(options)
  else return build(analysis, pipeline)
}
