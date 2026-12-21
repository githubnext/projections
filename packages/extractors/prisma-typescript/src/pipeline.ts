import {Context, Pipeline, stageNames, type Stage, type StageName} from '@githubnext/projections-sdk/extractor'
import type {Extraction as Document} from '@githubnext/projections-sdk/schemas'
import {RESERVED, type Analysis, type ContractContext} from './items.ts'
import {addKeys} from './keys.ts'
import {addForeignKeys, addManyToMany} from './relations.ts'
import {addEnums, addTables} from './tables.ts'

import type {ContractJson} from './contract.ts'
import {contractOptions, read, type ContractRequest, type Options} from './read.ts'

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
 * The default entry point: read the revision's contract and build its extraction. `compose` gets the definition's options
 * and returns the pipeline, the default build unless given.
 */
export async function extract(request: ContractRequest, compose: (options: Options) => Pipeline<Analysis> = defaults): Promise<Extraction> {
  const options = contractOptions(request)
  const analysis = read(request, options)
  return analysis === undefined ? absent(options) : build(analysis, compose(options))
}
