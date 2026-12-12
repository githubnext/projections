// Which groups of identical changes can be drawn as one card (`foldIdenticalChanges`), and what each card stands for.
import {isContainment, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '../model.js'
import type {Containment} from '../mass-fold/groups.js'
import {sides} from '../scope-parts.js'
import {changedKeys} from './delta.js'
import {cardFields} from './model.js'

/** The one value every item has, or undefined when they differ or there are none. */
function only<T>(values: readonly T[]): T | undefined {
  const [first] = values
  return values.every(value => value === first) ? first : undefined
}

/** Whether an entity row holds another row the model draws, in either revision: its parts would have to go with it. */
const holds = (tree: Containment, id: string) => sides.some(side => (tree.childrenOf[side].get(id) ?? []).length > 0)

/**
 * The container an entity row sits in, the same in every revision that has it (`''` at the top level); undefined when
 * it moved, as a card drawn for it could sit in only one of them.
 */
export function stableParent(tree: Containment, row: Pick<EntityChange<Entity>, 'id' | 'before' | 'after'>): string | undefined {
  const parents = sides.filter(side => row[side] !== undefined).map(side => tree.parentOf[side].get(row.id) ?? '')
  const [first = ''] = parents
  return parents.every(parent => parent === first) ? first : undefined
}

/** A group of entity changes, planned: undefined when its members aren't alike enough to draw as one card. */
export function entityPlan(model: ComparisonModel, rows: readonly EntityChange<Entity>[], tree: Containment) {
  const status = only(rows.map(row => row.status))
  const kind = only(rows.map(row => (row.after ?? row.before)?.kind))
  const parent = only(rows.map(row => stableParent(tree, row)))
  if (status === undefined || status === 'unchanged' || kind === undefined || parent === undefined) return undefined
  if (rows.some(row => holds(tree, row.id))) return undefined
  // The card holds the shared change in its own data: a change it couldn't hold so (to a label, or to a field the card
  // says something else in) is drawn on the members' own cards.
  const modified = status === 'modified'
  if (rows.some(row => changedKeys(row).some(key => (modified && !key.startsWith('data.')) || cardFields.has(key)))) return undefined
  // A relationship of a member that changed is a change of its own, which the card would take into its own links.
  const members = new Set(rows.map(row => row.id))
  const touches = (row: EntityChange<Relationship>) =>
    sides.some(side => {
      const item = row[side]
      return item !== undefined && [item.from, item.to].some(end => members.has(model.entityRow[side].get(end) ?? ''))
    })
  if (model.relationships.some(row => row.status !== 'unchanged' && touches(row))) return undefined
  return {status, kind, memberKind: kind, parent, items: rows.map(row => row.id)}
}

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
  const entities = new Map(model.entities.map(row => [row.id, row]))
  const members = new Set(rows.map(row => row.id))
  const drawnFor = new Set<string>()
  const contains = {before: isContainment(model.before), after: isContainment(model.after)}
  for (const row of model.relationships) {
    if (members.has(row.id)) continue
    for (const side of sides) {
      const item = row[side]
      if (!item) continue
      const from = model.entityRow[side].get(item.from)
      const to = model.entityRow[side].get(item.to)
      // A container holding the item is where the card goes, not something else it is drawn for.
      if (contains[side](item) && from !== undefined && to !== undefined && tree.parentOf[side].get(to) === from) continue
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
