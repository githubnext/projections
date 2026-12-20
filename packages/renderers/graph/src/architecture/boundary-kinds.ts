// Which entity kinds the architecture renderer may draw as boundaries round what they contain.
import {moduleGroups, type ComparisonModel} from '@githubnext/projections-renderer-kit'
import {unionGraph} from './union.js'

/**
 * The entity kinds the presentation knows as boundaries, which lead with their own icon: modules, packages and Aspire
 * AppHosts (`aspire-app-model`), each round the resources it declares.
 */
export const architectureBoundaryKinds: readonly string[] = ['module', 'package', 'app-host']

/**
 * The entity kinds that may be drawn as boundaries in `model` (proposed rule: nesting follows `contains`, not a kind
 * list): the known boundary kinds, and the kind of every entity that `contains` another in either revision, such as a
 * custom extractor's `service` holding its endpoints. Which entities of those kinds become boundaries is still
 * `moduleGroups`' rule: containment must be all they take part in, no child may have two containers, and there may be
 * no cycle; a container with any other relationship stays a card.
 */
export function boundaryKindsOf(model: Pick<ComparisonModel, 'before' | 'after' | 'entities' | 'entityRow'>): string[] {
  const kinds = new Set(architectureBoundaryKinds)
  const rows = new Map(model.entities.map(row => [row.id, row]))
  // Every kind a container's row has in either revision: the union draws a row as one of them, so an entity that
  // becomes a container as it changes kind (a `component` that is a `service` holding endpoints After) still nests.
  for (const [extraction, rowOf] of [
    [model.before, model.entityRow.before],
    [model.after, model.entityRow.after],
  ] as const) {
    for (const relationship of extraction.relationships) {
      if (relationship.kind !== 'contains') continue
      const row = rows.get(rowOf.get(relationship.from) ?? relationship.from)
      for (const entity of [row?.before, row?.after]) if (entity) kinds.add(entity.kind)
    }
  }
  return [...kinds]
}

/**
 * The rows the canvas draws as boundaries round their members (`moduleGroups` over the union it lays out, see
 * `unionGraph`, with the kinds `boundaryKindsOf` allows): a heading with no field body, even in the diff. A container
 * without members, or one with any other relationship, is drawn as a card.
 */
export function boundaryRows(model: ComparisonModel): (row: {id: string}) => boolean {
  const union = unionGraph(model)
  const groups = moduleGroups(union.nodes, union.edges, boundaryKindsOf(model))
  return row => groups.has(row.id)
}
