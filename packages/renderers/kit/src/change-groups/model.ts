// Groups of identical changes (see `identicalChangeGroups`): what a group is, and what its card says.
export {identicalGroupMinimum} from '../constants.js'

/**
 * Changes a person reads as one: the same change to items of the same kind, such as one middleware call added to 40
 * routes. A group is a count, never an omission: each member is still a change of its own. Shaped as a comparison's
 * step is (its `changes`, by ID), so groups a comparison carries feed the kit as they are.
 */
export interface ChangeGroup {
  /** Unique among a model's groups. */
  id: string
  /** Its members, by their rows' IDs in the model, in the model's order: two or more. */
  changes: readonly string[]
  /** What the members share, in words, when the group's source says so. */
  summary?: string | undefined
}

/** The ID prefix of the cards and links `foldIdenticalChanges` adds. */
export const identicalGroupPrefix = 'pk-same:'

/** Whether an item is a card or link `foldIdenticalChanges` adds. */
export const isIdenticalGroup = (id: string) => id.startsWith(identicalGroupPrefix)

/** How `identicalChangeGroups` groups. */
export interface IdenticalGroupOptions {
  /** The fewest identical changes that group (`identicalGroupMinimum` by default; never fewer than two). */
  minimum?: number
}

/** The `data` fields a group's card says its own things in (its count, whether it is open): no member's change to them folds. */
export const cardFields: ReadonlySet<string> = new Set(['data.count', 'data.open'])
