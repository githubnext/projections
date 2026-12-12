// Which groups of relationship changes can be drawn as one card (`foldIdenticalChanges`): the items at their other ends.
import {isContainment, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Relationship} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '../model.js'
import type {Containment} from '../mass-fold/groups.js'
import {sides} from '../scope-parts.js'
import {holds, only, stableParent} from './plans.js'

/**
 * A group of relationship changes, planned: the end they share, and the items at their other ends, which the card
 * stands for. Undefined unless each other end is a different unchanged item, of one kind, in one container, drawn
 * only for the group (the group's relationships and its containment are all the model draws of it), so folding it
 * hides no change and nothing else.
 */
export function relationshipPlan(model: ComparisonModel, rows: readonly EntityChange<Relationship>[], tree: Containment) {
  const status = only(rows.map(row => row.status))
  const memberKind = only(rows.map(row => (row.after ?? row.before)?.kind))
  if (status === undefined || status === 'unchanged' || memberKind === undefined) return undefined
  const contains = {before: isContainment(model.before), after: isContainment(model.after)}
  // A change of containment is where an item sits, which a card standing in for the items can't say.
  if (rows.some(row => sides.some(side => row[side] !== undefined && contains[side](row[side])))) return undefined
  const ends = rows.map(row => {
    const item = row.after ?? row.before
    const side = row.after ? 'after' : 'before'
    return item && {from: model.entityRow[side].get(item.from), to: model.entityRow[side].get(item.to)}
  })
  const varying = (['from', 'to'] as const).find(end => {
    const other = end === 'from' ? 'to' : 'from'
    return only(ends.map(found => found?.[other])) !== undefined
  })
  if (varying === undefined) return undefined
  const items = ends.map(found => found?.[varying])
  // The end the group shares stays drawn on its own, even where a member joins it to itself.
  const shared = ends[0]?.[varying === 'from' ? 'to' : 'from']
  if (items.includes(shared)) return undefined
  const entities = new Map(model.entities.map(row => [row.id, row]))
  const members = new Set(rows.map(row => row.id))
  const drawnFor = new Set<string>()
  for (const row of model.relationships) {
    if (members.has(row.id)) continue
    for (const side of sides) {
      const item = row[side]
      if (!item) continue
      const from = model.entityRow[side].get(item.from)
      const to = model.entityRow[side].get(item.to)
      // A container holding the item is where the card goes, not something else it is drawn for, while that
      // containment stays as it was.
      const placing = row.status === 'unchanged' && row.renamed !== true && contains[side](item)
      if (placing && from !== undefined && to !== undefined && tree.parentOf[side].get(to) === from) continue
      if (from !== undefined) drawnFor.add(from)
      if (to !== undefined) drawnFor.add(to)
    }
  }
  const alike = items.every((id, index) => {
    const row = id === undefined ? undefined : entities.get(id)
    return row?.status === 'unchanged' && !row.renamed && !drawnFor.has(row.id) && !holds(tree, row.id) && items.indexOf(id) === index
  })
  const kind = only(items.map(id => (id === undefined ? undefined : (entities.get(id)?.after?.kind ?? entities.get(id)?.before?.kind))))
  const parent = only(
    items.map(id => {
      const row = id === undefined ? undefined : entities.get(id)
      return row && stableParent(tree, row)
    }),
  )
  if (!alike || kind === undefined || parent === undefined) return undefined
  return {status, kind, memberKind, parent, items: items.filter(id => id !== undefined)}
}
