import {Flow, Passes, type Pass} from '@githubnext/projections-sdk/decomposition'
import type {Extraction as Document} from '@githubnext/projections-sdk/schemas'
import {RESERVED, type Analysis, type ContractFlow} from './items.ts'
import {addKeys} from './keys.ts'
import {addForeignKeys, addManyToMany} from './relations.ts'
import {addEnums, addTables} from './tables.ts'

import type {ContractJson} from './contract.ts'
import {contractOptions, read, type ContractContext, type Options} from './read.ts'

/** A named step of the extension's build. */
export type ContractPass = Pass<Analysis>

/** Adds each enum: database enum types and value sets. */
export const PASS_ENUMS = 'enums'
/** Adds each table and its columns. A pass that reads every column goes after it. */
export const PASS_TABLES = 'tables'
/** Adds each primary key, unique constraint and index. */
export const PASS_KEYS = 'keys'
/** Adds each foreign key. */
export const PASS_FOREIGN_KEYS = 'foreign-keys'
/** Adds each many-to-many relation between two tables. */
export const PASS_MANY_TO_MANY = 'many-to-many'

/** The extraction's schema. */
export const SCHEMA = 'database/v0'

/** What the extraction always leaves out, listed in `metadata.limitations`. */
export const LIMITATIONS: readonly string[] = [
  "Prisma 8's contract (contract.json), not a live database or migration history; no database connection is involved.",
  'The contract records no source locations, so evidence names the contract file without a line.',
  'Columns read as the database stores them (int4, varchar(160)); the contract records no Prisma scalar type names or native type attributes.',
  'A join table is a table, as the database has it; documentation comments are not in the contract.',
]

const pass = (name: string, run: (flow: ContractFlow) => void): ContractPass => ({name, run})

/** The default build: the extension's passes in order. No input changes them yet; `options` keeps the shape a build takes. */
export function defaults(_options: Options = {}): Passes<Analysis> {
  return new Passes([
    pass(PASS_ENUMS, addEnums),
    pass(PASS_TABLES, addTables),
    pass(PASS_KEYS, addKeys),
    pass(PASS_FOREIGN_KEYS, addForeignKeys),
    pass(PASS_MANY_TO_MANY, addManyToMany),
  ])
}

/** An extraction of `database/v0`, as the runner reads it. */
export type Extraction = Document

/** Build the extraction of one contract with `passes`. */
export async function build(analysis: Analysis, passes: Passes<Analysis>): Promise<Extraction> {
  const flow = new Flow<Analysis>(analysis, RESERVED)
  await passes.run(flow)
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
    ...(flow.metadata as Record<string, ContractJson>),
  }
  return {protocolVersion: 0, schema: SCHEMA, entities: flow.graph.entities(), relationships: flow.graph.relationships(), metadata}
}

/** An absent extraction: the revision has no contract (one from before the project adopted Prisma 8). */
export function absent(options: Options): Extraction {
  const missing = options.contract ?? '**/contract.json'
  return {protocolVersion: 0, schema: SCHEMA, presence: 'absent', missingInputs: [missing], entities: [], relationships: []}
}

/**
 * The default entry point: read the revision's contract and build its extraction. `compose` gets the definition's options
 * and returns the passes, the default build unless given.
 */
export async function extract(context: ContractContext, compose: (options: Options) => Passes<Analysis> = defaults): Promise<Extraction> {
  const options = contractOptions(context)
  const analysis = read(context, options)
  return analysis === undefined ? absent(options) : build(analysis, compose(options))
}
