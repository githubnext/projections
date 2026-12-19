// What the Prisma 5–7 reader's default build shares: its context, its reserved ID namespaces, and how it adds items with
// their evidence lines.
import type {Edge, Context, Node} from '@githubnext/projections-sdk/extractor'
import {relationshipId} from '../ids.ts'
import {RESERVED as CONTRACT_RESERVED} from '../items.ts'
import type {DmmfField} from './dmmf.ts'
import type {SchemaAnalysis} from './read.ts'
import type {Location} from './spans.ts'

/** The context the reader's stages share. */
export type SchemaContext = Context<SchemaAnalysis>

/** The ID namespaces the default build's items use, which a team's own items can't: the contract reader's, and views. */
export const RESERVED = [...CONTRACT_RESERVED, 'view'] as const

/** Where an item came from: the scanned line of its block, field or block attribute. */
export function evidence(location: Location | undefined): Node['evidence'] {
  return location === undefined ? [] : [{kind: 'prisma-schema', source: location.file, location: {line: location.line}}]
}

/** Adds a built-in item with its evidence; returns its ID. */
export function add(context: SchemaContext, node: Omit<Node, 'evidence' | 'confidence'>, at: Location | undefined): string {
  context.graph.entity({...node, confidence: 'authoritative', evidence: evidence(at) ?? []})
  return node.id
}

/** Connects two items with prisma-schema's relationship ID: its kind, ends and discriminator. */
export function connect(
  context: SchemaContext,
  kind: string,
  ends: readonly [string, string],
  at: Location | undefined,
  discriminator = '',
  data?: Edge['data'],
): void {
  const [from, to] = ends
  context.graph.connect({
    id: relationshipId(kind, from, to, discriminator),
    kind,
    from,
    to,
    confidence: 'authoritative',
    evidence: evidence(at) ?? [],
    ...(data === undefined ? {} : {data}),
  })
}

/** Whether a field is a column: a scalar or an enum, not a relation or a composite type. */
export function isColumn(field: DmmfField): boolean {
  return field.kind === 'scalar' || field.kind === 'enum'
}
