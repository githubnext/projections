// Folding mass changes: the siblings that fold, and the cards that stand for them.
import {humanizeKind, isContainment} from '@githubnext/projections-renderer-sdk/presentation'
import type {Extraction} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '../model.js'
import {sides, type Side} from '../scope-parts.js'
import {massFoldLabel, massFoldMinimum, massFoldPrefix, sideOf, type MassFold, type MassFoldOptions, type MassStatus} from './model.js'

/** Each side's containment: what holds each entity row, and what each holds. */
export interface Containment {
  parentOf: Record<Side, Map<string, string>>
  childrenOf: Record<Side, Map<string, string[]>>
}

export function containmentOf(model: ComparisonModel): Containment {
  const tree: Containment = {parentOf: {before: new Map(), after: new Map()}, childrenOf: {before: new Map(), after: new Map()}}
  for (const side of sides) {
    const contains = isContainment(model[side])
    const rowOf = model.entityRow[side]
    for (const relationship of model[side].relationships) {
      if (!contains(relationship)) continue
      const parent = rowOf.get(relationship.from)
      const child = rowOf.get(relationship.to)
      if (parent === undefined || child === undefined || parent === child || tree.parentOf[side].has(child)) continue
      tree.parentOf[side].set(child, parent)
      tree.childrenOf[side].set(parent, [...(tree.childrenOf[side].get(parent) ?? []), child])
    }
  }
  return tree
}

/** Siblings that only one revision has. */
export interface SiblingGroup {
  status: MassStatus
  parent: string | undefined
  kind: string
  items: string[]
}

/** Entity rows only one revision has, by status, container and kind; a part leaving (or arriving) with its container goes with it. */
export function siblingGroups(model: ComparisonModel, tree: Containment): SiblingGroup[] {
  const statusOf = new Map(model.entities.map(row => [row.id, row.status]))
  const groups = new Map<string, SiblingGroup>()
  for (const row of model.entities) {
    if (row.status !== 'removed' && row.status !== 'added') continue
    const status = row.status
    const side = sideOf(status)
    const entity = row[side]
    const parent = tree.parentOf[side].get(row.id)
    if (!entity || (parent !== undefined && statusOf.get(parent) === status)) continue
    const key = `${status}\n${parent ?? ''}\n${entity.kind}`
    const group = groups.get(key) ?? {status, parent, kind: entity.kind, items: []}
    group.items.push(row.id)
    groups.set(key, group)
  }
  return [...groups.values()]
}

/** What folding adds and hides, as it is built. */
export interface Folding<X extends Extraction> {
  folds: Map<string, Omit<MassFold, 'presents'> & {presents: string[]}>
  /** Each hidden row and the card or link drawn for it. */
  hidden: Map<string, string>
  rows: ComparisonModel<X>['entities']
  links: ComparisonModel<X>['relationships']
  stands: Map<string, string[]>
  /** Each fold's container and the link that puts the card in it. */
  holders: Map<string, {parent: string; link: string}>
}

/** The cards for every group of `minimum` or more, and the link from each card's container. */
export function foldGroups<X extends Extraction>(
  model: ComparisonModel<X>,
  tree: Containment,
  groups: readonly SiblingGroup[],
  options: MassFoldOptions,
): Folding<X> {
  const minimum = Math.max(2, options.minimum ?? massFoldMinimum)
  const open = options.open ?? new Set<string>()
  const rows = new Map(model.entities.map(row => [row.id, row]))
  const folding: Folding<X> = {folds: new Map(), hidden: new Map(), rows: [], links: [], stands: new Map(), holders: new Map()}
  for (const {status, parent, kind, items} of groups) {
    if (items.length < minimum) continue
    const side = sideOf(status)
    const id = `${massFoldPrefix}${status}:${kind}:${parent ?? ''}`
    const opened = open.has(id)
    // The items and every part they hold that leaves (or arrives) with them.
    const members: string[] = []
    const stack = items.toReversed()
    for (let item = stack.pop(); item !== undefined; item = stack.pop()) {
      members.push(item)
      stack.push(...(tree.childrenOf[side].get(item) ?? []).filter(child => rows.get(child)?.status === status).toReversed())
    }
    if (!opened) for (const member of members) folding.hidden.set(member, id)
    const label = massFoldLabel(items.length, status, options.noun?.(kind) ?? humanizeKind(kind), opened, options.locale)
    folding.folds.set(id, {id, status, kind, items, presents: members, open: opened, label})
    folding.stands.set(id, items)
    const entity: X['entities'][number] = {id, kind, label, data: {count: items.length, ...(opened ? {open: true} : {})}}
    folding.rows.push({id, [side]: entity, status, correspondence: 'exact'})
    const holder = parent === undefined ? undefined : rows.get(parent)?.[side]
    if (parent === undefined || !holder) continue
    const link = `${id}:contains`
    const contains: X['relationships'][number] = {id: link, kind: 'contains', from: holder.id, to: id}
    folding.links.push({id: link, [side]: contains, status, correspondence: 'exact'})
    folding.stands.set(link, items)
    folding.holders.set(id, {parent, link})
  }
  return folding
}
