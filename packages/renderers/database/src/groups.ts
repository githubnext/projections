// Namespace groups: a schema whose tables are in two or more namespaces (`data.namespace`, such as PostgreSQL's
// `billing`) draws each named namespace's tables together, in a box of its own, each ranked by its own keys. Tables with
// no namespace come first, in no box. A schema with one namespace or none draws as it would without them.
import type {Entity} from '@githubnext/projections-schemas'
import {compareIds} from '@githubnext/projections-renderer-kit'
import type {SchemaBox, SchemaLayout, SchemaModel} from './schema.js'
import type {FrameGroup, SchemaFrame} from './frame.js'
import {lerp, lerpBox} from './fading.js'
import {groupMetrics} from './constants.js'

/** An entity's namespace, or '' for none. */
export function namespaceOf(entity: Entity | undefined): string {
  const value = (entity?.data as {namespace?: unknown} | undefined)?.namespace
  return typeof value === 'string' ? value : ''
}

/** How one stage groups its cards: each card's namespace ('' for none) and the namespaces' order, top to bottom. */
export interface Bands {
  groupOf: (card: string) => string
  order: readonly string[]
}

/** Room a namespace takes above its cards: its box's padding and heading; none without a namespace. */
export const headroom = (group: string) => (group ? groupMetrics.heading + groupMetrics.pad : 0)
/** Room a namespace takes below its cards: its box's padding; none without a namespace. */
export const footroom = (group: string) => (group ? groupMetrics.pad : 0)
/** Room between the lowest card of namespace `above` and the highest of `below`. */
export const bandSpacing = (above: string, below: string) => footroom(above) + groupMetrics.gap + headroom(below)

/**
 * The order of the namespaces every stage shares, or none when the schema has one namespace at most (every table in it,
 * or none named): then it draws as it would without them. Tables with no namespace come first, then the namespaces the
 * most keys from other namespaces reference, then by name.
 */
export function sharedOrder(models: readonly SchemaModel[]): readonly string[] | undefined {
  const names = new Set(models.flatMap(model => model.tables.map(card => model.namespaces.get(card) ?? '')))
  if (names.size < 2) return undefined
  const reached = new Map<string, number>()
  for (const model of models) {
    for (const link of model.links) {
      const [from, to] = [model.namespaces.get(link.dependent) ?? '', model.namespaces.get(link.principal) ?? '']
      if (from !== to) reached.set(to, (reached.get(to) ?? 0) + 1)
    }
  }
  return [...names].toSorted(
    (a, b) => Number(a !== '') - Number(b !== '') || (reached.get(b) ?? 0) - (reached.get(a) ?? 0) || compareIds(a, b),
  )
}

/** One stage's bands: each card in the namespace that stage gives it, in the shared order. */
export function bandsOf(model: SchemaModel, order: readonly string[] | undefined): Bands | undefined {
  return order && {groupOf: card => model.namespaces.get(card) ?? '', order}
}

/** Whether a key joins two namespaces: it doesn't rank either table, or pull one toward the other. */
export const crossesNamespaces = (model: SchemaModel, link: {dependent: string; principal: string}) =>
  (model.namespaces.get(link.dependent) ?? '') !== (model.namespaces.get(link.principal) ?? '')

/**
 * `layout` with each named namespace's box round its cards, and everything moved right by a box's padding, so every
 * stage of a grouped schema shares one frame of reference whichever namespaces reach its left edge.
 */
export function withGroups(layout: SchemaLayout, bands: Bands | undefined): SchemaLayout {
  if (!bands) return layout
  const {pad} = groupMetrics
  const members = new Map<string, SchemaBox[]>()
  for (const [card, box] of layout.tables) {
    const group = bands.groupOf(card)
    if (group) members.set(group, [...(members.get(group) ?? []), box])
  }
  const groups = new Map<string, SchemaBox>()
  for (const [group, boxes] of members) {
    const left = Math.min(...boxes.map(box => box.x))
    const right = Math.max(...boxes.map(box => box.x + box.width))
    const top = Math.min(...boxes.map(box => box.y)) - headroom(group)
    const bottom = Math.max(...boxes.map(box => box.y + box.height)) + footroom(group)
    groups.set(group, {x: left, y: top, width: right - left + 2 * pad, height: bottom - top})
  }
  const tables = new Map([...layout.tables].map(([id, box]) => [id, {...box, x: box.x + pad}]))
  const routes = new Map([...layout.routes].map(([key, points]) => [key, points.map(point => ({...point, x: point.x + pad}))]))
  const bottom = Math.max(layout.height, ...[...groups.values()].map(box => box.y + box.height))
  return {...layout, tables, routes, groups, width: layout.width + 2 * pad, height: bottom}
}

/**
 * The namespaces between two stages' layouts: one both draw moves between its boxes, one only one draws stays at its
 * box. Each is as present as the most present of its tables, so a box arrives and leaves with them.
 */
export function frameGroups(
  layouts: readonly SchemaLayout[],
  {from, to, mix}: SchemaFrame['stage'],
  tables: readonly {entity: Entity; opacity: number}[],
): FrameGroup[] {
  const a = layouts[from]?.groups ?? new Map<string, SchemaBox>(),
    b = layouts[to]?.groups ?? new Map<string, SchemaBox>()
  const presence = new Map<string, number>()
  for (const table of tables) {
    const name = namespaceOf(table.entity)
    if (name) presence.set(name, Math.max(presence.get(name) ?? 0, table.opacity))
  }
  return [...new Set([...a.keys(), ...b.keys()])].toSorted(compareIds).flatMap(name => {
    const before = a.get(name),
      after = b.get(name)
    const box = before && after ? lerpBox(before, after, mix) : (before ?? after)
    const opacity = presence.get(name) ?? 0
    return box && opacity > 0 ? [{name, box, opacity}] : []
  })
}

/** The namespaces of a view change's frame (`morphSchemaFrame`): each moves between the two frames' boxes, or fades. */
export function morphGroups(from: readonly FrameGroup[] | undefined, to: readonly FrameGroup[] | undefined, mix: number): FrameGroup[] {
  const before = new Map((from ?? []).map(group => [group.name, group]))
  const names = new Set((to ?? []).map(group => group.name))
  const moved = (group: FrameGroup) => {
    const old = before.get(group.name)
    if (!old) return {...group, opacity: group.opacity * mix}
    return {...group, box: lerpBox(old.box, group.box, mix), opacity: lerp(old.opacity, group.opacity, mix)}
  }
  const leaving = (from ?? []).filter(group => !names.has(group.name))
  return [...(to ?? []).map(moved), ...leaving.map(group => ({...group, opacity: group.opacity * (1 - mix)}))]
}
