// What the folder asks the CLI to describe, and the sides it names (`GET /api/view`).
import type {ViewDescription} from '@githubnext/projections-schemas/runner'
import type {Choice} from '../choices/model.ts'
import type {ViewInput} from '../cli-facts.ts'
import type {SideLabel} from '../labels.ts'

/** A pair's sides as the CLI names them, and whether it runs backwards. */
export interface PairLabels {
  before?: SideLabel
  after: SideLabel
  backwards: boolean
}

/** A description's sides, as labels. */
export const sideLabels = (view: ViewDescription): PairLabels => ({
  ...(view.before ? {before: view.before} : {}),
  after: view.after,
  backwards: view.backwards,
})

/** What to ask the CLI to describe for a choice: its identity, and a pair or title it can't resolve again. */
export function viewInput(choice: Choice | undefined): ViewInput {
  if (!choice) return {}
  return {choice: choice.id, ...(choice.pair ? {pair: choice.pair} : {}), ...(choice.title ? {title: choice.title} : {})}
}

/**
 * The description to keep once the CLI answers: its answer, unless the person picked another choice while it was asked
 * (`asked` isn't `remembered` any more), whose own description, held or still coming, describes what they picked.
 */
export function latestView(at: {
  asked: Choice | undefined
  remembered: Choice | undefined
  answered: ViewDescription
  held: ViewDescription | undefined
}): ViewDescription | undefined {
  return at.asked === at.remembered ? at.answered : at.held
}

/**
 * Whether a pick's description came too late to apply: the person picked another choice since, or a refresh already
 * described this one with newer refs (a new merge base), and that description stands.
 */
export function supersededPick(at: {
  picked: Choice
  remembered: Choice | undefined
  viewed: ViewDescription | undefined
  view: ViewDescription | undefined
}): boolean {
  return at.picked !== at.remembered || at.viewed !== at.view
}
