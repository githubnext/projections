// A card's names as its header shows them: without the namespace of the box it's drawn in, and, in the diff, old → new
// for a card renamed or moved to another namespace (`groups.ts` draws the boxes).
import type {Entity} from '@githubnext/projections-schemas'
import {namespaceOf} from './groups.js'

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
 * Whether a card's header compares and shows names whole (`qualifiedName`): in a schema grouped by namespace (`box`), or
 * for a card that moved to another namespace (`before`, in a diff), boxes or not, so the move always shows.
 */
const namesWhole = (after: Named, before: Named | undefined, box: string | undefined) =>
  box !== undefined || (before !== undefined && before.namespace !== after.namespace)

/**
 * What a card's header shows: its name and, for a card renamed or moved to another namespace (`before`, in a diff), its
 * old one. Names are compared whole (`namesWhole`), so a move between namespaces shows even when the label stays, and
 * in a schema grouped by namespace (`box`, the namespace whose box the card is drawn in, '' for none) each is shown
 * without the box's namespace (`nameInBox`); where that would make the two read the same (a move from the default
 * namespace, `events → events`), the new name keeps its namespace (`events → analytics.events`). Otherwise a card shows
 * its label, and its old label where that changed.
 */
export function headerNames(after: Named, before: Named | undefined, box: string | undefined): {name: string; was?: string} {
  if (!namesWhole(after, before, box)) {
    return before && before.label !== after.label ? {name: after.label, was: before.label} : {name: after.label}
  }
  const whole = qualifiedName(after)
  const name = nameInBox(whole, box ?? '')
  const old = before && qualifiedName(before)
  if (old === undefined || old === whole) return {name}
  const was = nameInBox(old, box ?? '')
  return {name: was === name ? whole : name, was}
}

/**
 * A card header's names (`headerNames`) for the versions `entity` and, in a diff, `before`, with what its title and
 * accessible name say, its names whole (`billing.invoices (was billing.bills)`), and whether the names it shows leave
 * any of that out, which only those then say.
 */
export function headerLabels(entity: Entity, before: Entity | undefined, box: string | undefined) {
  const whole = namesWhole(namedOf(entity), before && namedOf(before), box)
  const full = (version: Entity) => (whole ? qualifiedName(namedOf(version)) : version.label)
  const {name, was} = headerNames(namedOf(entity), before && namedOf(before), box)
  const wholeWas = was === undefined || !before ? undefined : full(before)
  const described = wholeWas === undefined ? full(entity) : `${full(entity)} (was ${wholeWas})`
  return {name, was, described, shortened: name !== full(entity) || was !== wholeWas}
}
