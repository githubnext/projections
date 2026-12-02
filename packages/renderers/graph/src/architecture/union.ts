// The union of a comparison's two revisions, as the graph canvas lays it out.
import {compareIds, type ComparisonModel, type LayoutEdge, type LayoutNode} from '@githubnext/projections-renderer-kit'

/**
 * The union of a comparison's revisions as the graph canvas lays it out, as the kit's summary nouns read it: a node per
 * entity row, of the first of its kinds, and a relationship whose ends differ between the revisions as both its old and
 * its new edge, between entity rows.
 */
export function unionGraph(model: ComparisonModel): {nodes: LayoutNode[]; edges: LayoutEdge[]} {
  const nodes = model.entities.map(row => ({
    id: row.id,
    kind: [row.before?.kind, row.after?.kind].filter((kind): kind is string => kind !== undefined).toSorted(compareIds)[0] ?? '',
  }))
  const edges: LayoutEdge[] = []
  for (const change of model.relationships) {
    const end = (side: 'before' | 'after') => {
      const row = change[side]
      const map = model.entityRow[side]
      const from = row && map.get(row.from),
        to = row && map.get(row.to)
      return row && from !== undefined && to !== undefined ? {from, to, kind: row.kind} : undefined
    }
    const old = end('before'),
      next = end('after')
    if ((change.before && !old) || (change.after && !next)) continue
    if (next && old?.from === next.from && old.to === next.to) edges.push({id: change.id, ...next})
    else {
      if (old) edges.push({id: `${change.id}:before`, ...old})
      if (next) edges.push({id: `${change.id}:after`, ...next})
    }
  }
  return {nodes, edges}
}
