// What every part of the default build shares: the analysis passes read, the flow they build into, and how they add
// items with the IDs prisma-schema gives the same tables, columns, enums and constraints (./ids.ts).
import type {Edge, Flow, Node} from '@githubnext/projections-sdk/decomposition'
import type {Contract, Table} from './contract.ts'
import {relationshipId} from './ids.ts'

/** What passes share: the contract, where it came from, and what the composition has built so far. */
export interface Analysis {
  readonly contract: Contract
  /** The contract's path in the revision, or the config its emitted contract came from. */
  readonly source: string
  /** Whether `prisma contract emit` wrote the contract for this run (`inputs.emit`). */
  readonly emitted: boolean
}

/** The flow the extension's passes share. */
export type ContractFlow = Flow<Analysis>

/** The ID namespaces the built-in's items use, which an extension's own items can't. */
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

/** Where everything the extension adds comes from: the contract, which carries no source lines. */
export function evidence(flow: ContractFlow): NonNullable<Node['evidence']> {
  return [{kind: 'prisma-contract', source: flow.analysis.source}]
}

/** Adds a built-in item, with the extension's confidence and evidence; returns its ID. */
export function add(flow: ContractFlow, node: Omit<Node, 'evidence' | 'confidence'>): string {
  flow.graph.entity({...node, confidence: 'authoritative', evidence: evidence(flow)})
  return node.id
}

/** Connects two items with a relationship whose ID is prisma-schema's: its kind, ends and discriminator. */
export function connect(flow: ContractFlow, kind: string, from: string, to: string, discriminator = '', data?: Edge['data']): void {
  flow.graph.connect({
    id: relationshipId(kind, from, to, discriminator),
    kind,
    from,
    to,
    confidence: 'authoritative',
    evidence: evidence(flow),
    ...(data === undefined ? {} : {data}),
  })
}

/** Each storage namespace's tables, by namespace ID and table name. */
export function* tables(contract: Contract): Generator<[namespaceId: string, name: string, table: Table]> {
  for (const [namespaceId, namespace] of Object.entries(contract.storage.namespaces)) {
    for (const [name, table] of Object.entries(namespace.entries.table ?? {})) yield [namespaceId, name, table]
  }
}
