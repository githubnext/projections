// Mass changes (see `foldMassChanges`): what a fold is, how its card is labeled, and what shapes it.
import type {SummaryNoun} from '@githubnext/projections-renderer-sdk/protocol'
import type {Extraction} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '../model.js'
import type {Side} from '../scope-parts.js'

/**
 * The fewest sibling items removed (or added) together that fold into one card: twice a sibling block's
 * `blockMinimum`, two full lines of its tray, past which more cards add height without saying more than their count.
 * It is also where a stack of removed database tables alone outgrows a frame: on one schema, 48 removed tables drew a
 * frame 81,546 px tall, about 1,700 px a table, so a dozen pass the 20,000 px most hosts render.
 */
export const massFoldMinimum = 12

/** The ID prefix of the cards and links `foldMassChanges` adds. */
export const massFoldPrefix = 'pk-mass:'

/** Whether an item is a card or link `foldMassChanges` adds. */
export const isMassFold = (id: string) => id.startsWith(massFoldPrefix)

/** The statuses that fold: items that only one revision has. */
export type MassStatus = 'removed' | 'added'

/** One fold of sibling items removed or added together. */
export interface MassFold {
  /**
   * The fold card's row ID: `massFoldPrefix`, the status, the kind and the container's row ID, or for items with no
   * container, its first item's (`pk-mass:removed:table:legacy`, `pk-mass:added:item:a1`).
   */
  id: string
  /** Whether its items were removed or added: the card's status, and so its style. */
  status: MassStatus
  /** The folded items' kind, which the card takes. */
  kind: string
  /** The sibling entity rows it folds, in the model's order. */
  items: readonly string[]
  /**
   * Every row the card presents while closed: the siblings, the parts they contain and the relationships among them
   * or to them, for the card's `data-entity-aliases`.
   */
  presents: readonly string[]
  /** Whether it is open: its items drawn on their own, and the card the way to fold them again. */
  open: boolean
  /** The card's label: `48 tables removed`, or open, `Hide 48 removed tables`. */
  label: string
}

/** A model with its mass changes folded (`foldMassChanges`), and what each fold stands for. */
export interface MassFolded<X extends Extraction = Extraction> {
  /** The model with each fold's card and links in place of what they stand for, steps included. */
  model: ComparisonModel<X>
  /** Each fold, by its card's ID; empty when nothing folds (and `model` is the one passed). */
  folds: ReadonlyMap<string, MassFold>
  /** Each row a closed fold hides (entity or relationship), and the card or link drawn for it. */
  folded: ReadonlyMap<string, string>
  /** Each card and link a fold adds, and the rows it stands for: their step and emphasis are its. */
  stands: ReadonlyMap<string, readonly string[]>
}

/** How `foldMassChanges` folds. */
export interface MassFoldOptions {
  /** Folds the person opened, by card ID: their items are drawn, and the card stays as the way to fold them again. */
  open?: ReadonlySet<string>
  /** The fewest siblings that fold (`massFoldMinimum` by default). */
  minimum?: number
  /** A kind's words (the definition's noun); `humanizeKind` by default. */
  noun?: (kind: string) => SummaryNoun | undefined
  /** BCP 47 locale for the count (`en-US` by default). */
  locale?: string
  /**
   * Whether items outside any container fold together only when they share their neighbours (the default), so a
   * dependency graph's scattered removals stay apart. False where the top-level items share one namespace, as a database
   * schema's tables do: they fold by status and kind alone.
   */
  byNeighbours?: boolean
}

/** The side that has an item of this status. */
export const sideOf = (status: MassStatus): Side => (status === 'removed' ? 'before' : 'after')

/** A fold's card label: `48 tables removed`; open, `Hide 48 removed tables`. */
export function massFoldLabel(count: number, status: MassStatus, noun: SummaryNoun, open = false, locale = 'en-US'): string {
  const words = count === 1 ? noun.singular : noun.plural
  const number = count.toLocaleString(locale)
  return open ? `Hide ${number} ${status} ${words}` : `${number} ${words} ${status}`
}
