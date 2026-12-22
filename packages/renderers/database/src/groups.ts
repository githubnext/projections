// Namespace groups: a schema whose tables are in two or more namespaces (`data.namespace`, such as PostgreSQL's
// `billing`) draws each named namespace's tables together, in a box of its own, each ranked by its own keys. Tables with
// no namespace come first, in no box. A schema with one namespace or none draws as it would without them.
import type {Entity} from '@githubnext/projections-schemas'
import {compareIds} from '@githubnext/projections-renderer-kit'
import type {SchemaBox, SchemaLayout, SchemaModel} from './schema.js'
import type {FrameGroup, SchemaFrame} from './frame.js'
import {lerp, lerpBox} from './fading.js'
import {groupMetrics, groupReach, namespaceNoun} from './constants.js'
import type {TextSizer} from './text.js'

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

/** How wide a namespace's box must be for its heading: its name, the noun after it and the box's padding each side. */
export function headingWidth(sizer: TextSizer, name: string): number {
  return Math.ceil(sizer.width('name', name) + sizer.width('kind', namespaceNoun)) + 2 * groupMetrics.pad
}

/**
 * `layout` with each named namespace's box round its cards, at least as wide as its heading, and everything moved right
 * by a box's padding, so every stage of a grouped schema shares one frame of reference whichever namespaces reach its
 * left edge. The frame holds every box.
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
    const width = Math.max(right - left + 2 * pad, headingWidth(layout.sizer, group))
    groups.set(group, {x: left, y: top, width, height: bottom - top})
  }
  const tables = new Map([...layout.tables].map(([id, box]) => [id, {...box, x: box.x + pad}]))
  const routes = new Map([...layout.routes].map(([key, points]) => [key, points.map(point => ({...point, x: point.x + pad}))]))
  const width = Math.max(layout.width + 2 * pad, ...[...groups.values()].map(box => box.x + box.width))
  const bottom = Math.max(layout.height, ...[...groups.values()].map(box => box.y + box.height))
  return {...layout, tables, routes, groups, width, height: bottom}
}

/** A card drawn in a frame: its box and how present it is. */
interface DrawnCard {
  box: SchemaBox
  opacity: number
}

/**
 * `box` reaching round each of its namespace's drawn cards as it shows: all the way once a card is `groupReach` present,
 * so a card fading in or out is never visible outside its box, and the box's edge moves as smoothly as the card fades.
 */
export function encloseMembers(box: SchemaBox, group: string, members: readonly DrawnCard[]): SchemaBox {
  let [left, top, right, bottom] = [box.x, box.y, box.x + box.width, box.y + box.height]
  const {pad} = groupMetrics
  for (const card of members) {
    const reach = Math.min(1, card.opacity / groupReach)
    if (reach <= 0) continue
    left = Math.min(left, lerp(left, card.box.x - pad, reach))
    right = Math.max(right, lerp(right, card.box.x + card.box.width + pad, reach))
    top = Math.min(top, lerp(top, card.box.y - headroom(group), reach))
    bottom = Math.max(bottom, lerp(bottom, card.box.y + card.box.height + footroom(group), reach))
  }
  return {x: left, y: top, width: right - left, height: bottom - top}
}

/** A card's namespace in a stage ('' for none), or undefined when the stage doesn't draw it. */
const namespaceIn = (model: SchemaModel | undefined, card: string) =>
  model?.tables.includes(card) ? (model.namespaces.get(card) ?? '') : undefined

/**
 * The namespaces between two stages' layouts, each between its boxes, or at its box in the stage that has one. A box is
 * as present as its namespace's cards in each stage, blended as the stage moves, so it arrives and leaves with them,
 * even with a card that keeps its ID and moves to another namespace (its box in one stage, the other's in the next).
 * It reaches round each card that is its namespace's in both stages (`encloseMembers`).
 */
export function frameGroups(
  layouts: readonly SchemaLayout[],
  models: readonly SchemaModel[],
  {from, to, mix}: SchemaFrame['stage'],
  tables: readonly (DrawnCard & {change: {id: string}})[],
): FrameGroup[] {
  const a = layouts[from]?.groups ?? new Map<string, SchemaBox>(),
    b = layouts[to]?.groups ?? new Map<string, SchemaBox>()
  const [before, after] = [models[from], models[to]]
  const presence = (model: SchemaModel | undefined, name: string) =>
    Math.max(0, ...tables.filter(table => model?.namespaces.get(table.change.id) === name).map(table => table.opacity))
  return [...new Set([...a.keys(), ...b.keys()])].toSorted(compareIds).flatMap(name => {
    const was = a.get(name),
      now = b.get(name)
    const between = was && now ? lerpBox(was, now, mix) : (was ?? now)
    const opacity = lerp(was ? presence(before, name) : 0, now ? presence(after, name) : 0, mix)
    if (!between || opacity <= 0) return []
    // A card the stages agree is the namespace's, or that only one of them draws.
    const ours = (id: string) => {
      const [then, later] = [namespaceIn(before, id), namespaceIn(after, id)]
      return (then ?? name) === name && (later ?? name) === name && (then !== undefined || later !== undefined)
    }
    const members = tables.filter(table => ours(table.change.id))
    return [{name, box: encloseMembers(between, name, members), opacity}]
  })
}

/**
 * The namespaces of a view change's frame (`morphSchemaFrame`): each moves between the two frames' boxes, or fades, and
 * reaches round each of its cards as the frame draws them (`encloseMembers`), so a card the change reveals or hides is
 * never visible outside its box.
 */
export function morphGroups(
  from: readonly FrameGroup[] | undefined,
  to: readonly FrameGroup[] | undefined,
  mix: number,
  tables: readonly (DrawnCard & {entity: Entity})[],
): FrameGroup[] {
  const before = new Map((from ?? []).map(group => [group.name, group]))
  const names = new Set((to ?? []).map(group => group.name))
  const enclosed = (group: FrameGroup) => ({
    ...group,
    box: encloseMembers(
      group.box,
      group.name,
      tables.filter(table => namespaceOf(table.entity) === group.name),
    ),
  })
  const moved = (group: FrameGroup) => {
    const old = before.get(group.name)
    if (!old) return {...group, opacity: group.opacity * mix}
    return {...group, box: lerpBox(old.box, group.box, mix), opacity: lerp(old.opacity, group.opacity, mix)}
  }
  const leaving = (from ?? []).filter(group => !names.has(group.name))
  return [...(to ?? []).map(moved), ...leaving.map(group => ({...group, opacity: group.opacity * (1 - mix)}))].map(enclosed)
}
