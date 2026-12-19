// What every part of the default build shares: the analysis stages read, the context they build into, and how they add
// items with the IDs prisma-schema gives the same tables, columns, enums and constraints (./ids.ts).
import type {Edge, Context, Node} from '@githubnext/projections-sdk/extractor'
import type {Contract, Table} from './contract.ts'
import {relationshipId} from './ids.ts'

/** What stages share: the contract, where it came from, and what the composition has built so far. */
export interface Analysis {
  readonly contract: Contract
  /** The contract's path in the revision, or the config its emitted contract came from. */
  readonly source: string
  /** Whether `prisma contract emit` wrote the contract for this run (`inputs.emit`). */
  readonly emitted: boolean
}

/** The context the package's stages share. */
export type ContractContext = Context<Analysis>

/** The ID namespaces the built-in's items use, which a team's own items can't. */
export const RESERVED = [
  'table',
  'column',
  'constraint',
  'enum',
  'contains',
  'constrains',
  'references',
  'foreign-key',
  'enum-type',
  'many-to-many',
] as const

/** Where everything this package adds comes from: the contract, which carries no source lines. */
export function evidence(context: ContractContext): NonNullable<Node['evidence']> {
  return [{kind: 'prisma-contract', source: context.analysis.source}]
}

/** Adds a built-in item, with this package's confidence and evidence; returns its ID. */
export function add(context: ContractContext, node: Omit<Node, 'evidence' | 'confidence'>): string {
  context.graph.entity({...node, confidence: 'authoritative', evidence: evidence(context)})
  return node.id
}

/** Connects two items with a relationship whose ID is prisma-schema's: its kind, ends and discriminator. */
export function connect(context: ContractContext, kind: string, from: string, to: string, discriminator = '', data?: Edge['data']): void {
  context.graph.connect({
    id: relationshipId(kind, from, to, discriminator),
    kind,
    from,
    to,
    confidence: 'authoritative',
    evidence: evidence(context),
    ...(data === undefined ? {} : {data}),
  })
}

/** Each storage namespace's tables, by namespace ID and table name. */
export function* tables(contract: Contract): Generator<[namespaceId: string, name: string, table: Table]> {
  for (const [namespaceId, namespace] of Object.entries(contract.storage.namespaces)) {
    for (const [name, table] of Object.entries(namespace.entries.table ?? {})) yield [namespaceId, name, table]
  }
}
