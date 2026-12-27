// Namespace groups: a schema whose tables are in two or more namespaces (`data.namespace`, such as PostgreSQL's
// `billing`) draws each named namespace's tables together, in a box of its own, each ranked by its own keys. Tables with
// no namespace come first, in no box. A schema with one namespace or none draws as it would without them.
import type {Entity} from '@githubnext/projections-schemas'
import {compareIds} from '@githubnext/projections-renderer-kit'
import type {SchemaBox, SchemaLayout, SchemaModel} from './schema.js'
import {groupMetrics, namespaceNoun, slideSpan, slideStart} from './constants.js'
import {smooth} from './fading.js'
import type {TextSizer} from './text.js'

/** An entity's namespace, or '' for none. */
export function namespaceOf(entity: Entity | undefined): string {
  const value = (entity?.data as {namespace?: unknown} | undefined)?.namespace
  return typeof value === 'string' ? value : ''
}

/**
 * A card's name as the box of `namespace` shows it: without the namespace's prefix, which the box's heading already
 * says (`warehouses` in the catalog box, not `catalog.warehouses`). A name the prefix doesn't lead, such as the old name
 * of a table renamed into this namespace from another (`billing.tax_rates`), or a card in no box (`namespace` ''), is
 * shown whole. The name is presentation only: IDs, matching and the card's accessible name keep the whole name.
 */
export function nameInBox(name: string, namespace: string): string {
  const prefix = `${namespace}.`
  if (!namespace || !name.startsWith(prefix) || name.length === prefix.length) return name
  return name.slice(prefix.length)
}

/** A card's name and namespace ('' for none), as one version of it has them. */
export interface Named {
  label: string
  namespace: string
}

/** A card version's name and namespace. */
export const namedOf = (entity: Entity): Named => ({label: entity.label, namespace: namespaceOf(entity)})

/**
 * A card's whole name, with its namespace: its label where that already leads with the namespace (`sql-schema`'s
 * `billing.invoices`), else the namespace before it (Ecto's `events` in `analytics`), or the label alone with none.
 */
export function qualifiedName({label, namespace}: Named): string {
  if (!namespace || label.startsWith(`${namespace}.`)) return label
  return `${namespace}.${label}`
}

/**
 * What a card's header shows: its name and, for a card renamed or moved to another namespace (`before`, in a diff), its
 * old one. In a schema grouped by namespace (`box`, the namespace whose box the card is drawn in, '' for none), names
 * are compared whole (`qualifiedName`), so a move between namespaces shows even when the label stays, and each is shown
 * without the box's namespace (`nameInBox`); where that would make the two read the same (a move from the default
 * namespace, `events → events`), the new name keeps its namespace (`events → analytics.events`). Ungrouped, a card shows
 * its label, and its old label where that changed.
 */
export function headerNames(after: Named, before: Named | undefined, box: string | undefined): {name: string; was?: string} {
  if (box === undefined) return before && before.label !== after.label ? {name: after.label, was: before.label} : {name: after.label}
  const whole = qualifiedName(after)
  const name = nameInBox(whole, box)
  const old = before && qualifiedName(before)
  if (old === undefined || old === whole) return {name}
  const was = nameInBox(old, box)
  return {name: was === name ? whole : name, was}
}

/**
 * A card header's names (`headerNames`) for the versions `entity` and, in a diff, `before`, with what its title and
 * accessible name say, its names whole (`billing.invoices (was billing.bills)`), and whether the names it shows leave
 * any of that out, which only those then say.
 */
export function headerLabels(entity: Entity, before: Entity | undefined, box: string | undefined) {
  const whole = (version: Entity) => (box === undefined ? version.label : qualifiedName(namedOf(version)))
  const {name, was} = headerNames(namedOf(entity), before && namedOf(before), box)
  const wholeWas = was === undefined || !before ? undefined : whole(before)
  const described = wholeWas === undefined ? whole(entity) : `${whole(entity)} (was ${wholeWas})`
  return {name, was, described, shortened: name !== whole(entity) || was !== wholeWas}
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

/** Whether `card` is drawn in both stages, in a different namespace in each. */
export function movesNamespace(before: SchemaModel | undefined, after: SchemaModel | undefined, card: string): boolean {
  if (!before?.tables.includes(card) || !after?.tables.includes(card)) return false
  return (before.namespaces.get(card) ?? '') !== (after.namespaces.get(card) ?? '')
}

/**
 * How far the cards have moved between two stages at `mix`. When a card changes namespace (`movesNamespace`), it would
 * glide over the cards between its two boxes; instead it fades out of its box, as a row that changes order does
 * (`jumperOpacity`), the other cards then slide, and it fades into its new box at its new place. Otherwise the cards
 * move as the stage does.
 */
export function cardsMoved(before: SchemaModel | undefined, after: SchemaModel | undefined, mix: number): number {
  const jumps = before?.tables.some(card => movesNamespace(before, after, card)) ?? false
  return jumps ? smooth((mix - slideStart) / slideSpan) : mix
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
