// The step-sign rule for a list's items: how a `ValueList` item with a numeric `sign` (a renderer's `props.sign(row)`)
// grows its change's sign in on the progress clock, as a `Chip` does, without moving anything around it.
import type {ReactNode} from 'react'
import type {ChangeClassification} from '../emphasis.js'
import {signGrowthSteps} from './constants.js'

/**
 * A sign's growth on the progress clock (`stepSigns`), as `Chip` and `ValueList` draw it: 0 to 1 in steps of
 * `signGrowthSteps`, so every width a growing sign takes is a whole layout unit; 0 when it isn't a finite number.
 */
export function signGrowth(sign: number): number {
  return Number.isFinite(sign) ? Math.round(signGrowthSteps * Math.max(0, Math.min(1, sign))) / signGrowthSteps : 0
}

/** What a list item brings to the step-sign rule: its change, its previous value and the sign its renderer passed. */
export interface SignedItem {
  change?: ChangeClassification | undefined
  was?: ReactNode
  sign?: number | undefined
}

/**
 * An inline item's sign growth (`ValueItem.sign`): its share (`signGrowth`) when it grows on the progress clock, a
 * changed item with a numeric `sign`, in a list that draws signs, outside a held pane (which draws none). Else
 * undefined: the item is marked as its change says.
 */
export function stepSign(item: SignedItem, pane: 'before' | 'after' | undefined, signs: boolean): number | undefined {
  if (typeof item.sign !== 'number' || !signs || pane) return undefined
  if ((item.change ?? 'unchanged') === 'unchanged') return undefined
  return signGrowth(item.sign)
}

/** The change an item is drawn as: unchanged while its sign hasn't grown at all (both endpoints), else its own. */
export function steppedChange(change: ChangeClassification, growth: number | undefined): ChangeClassification {
  return growth === 0 ? 'unchanged' : change
}

/**
 * Whether a modified item draws its previous value and an arrow before its value (`was → label`): outside a held pane
 * (which shows its side's value), and only when its sign doesn't step. A stepping item shows one value, its `label`
 * (the value its step shows), whatever its growth: the previous value and arrow would change its width as its sign
 * grows in, and move everything after it.
 */
export function drawsPrevious(
  item: SignedItem,
  change: ChangeClassification,
  pane: 'before' | 'after' | undefined,
  growth: number | undefined,
): boolean {
  return change === 'modified' && item.was !== undefined && !pane && growth === undefined
}

/**
 * The room a growing item's sign takes while it hasn't grown at all (growth 0, the item drawn as an unchanged one):
 * an empty sign box, no wider than its growth (facts.css), so the item keeps one box at every growth, the stable-layout
 * check's (which grows it whole) included. Nothing for any other item, whose sign, if any, its mark draws.
 */
export function SignRoom({growth}: {growth: number | undefined}) {
  return growth === 0 ? <span className="pk-value-sign" aria-hidden="true" /> : null
}

/**
 * The attributes a growing item's element carries for facts.css: `data-projections-grows`, and its growth as
 * `--projections-grow` (which the stable-layout check sets to 1). None when it doesn't grow.
 */
export function growingItem(growth: number | undefined): {'data-projections-grows'?: ''; style?: Record<string, number>} {
  if (growth === undefined) return {}
  return {'data-projections-grows': '', style: {'--projections-grow': growth}}
}

/** The `sign` a chip-layout item passes its `Chip`: its own numeric sign when the list draws signs, else the list's. */
export function chipSign(item: SignedItem, signs: boolean): boolean | number {
  return signs && typeof item.sign === 'number' ? item.sign : signs
}
