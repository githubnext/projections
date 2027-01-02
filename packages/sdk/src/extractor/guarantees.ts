// What stages need and give (decision 0231): a stage says what it requires of earlier stages, and what it promises later
// ones, as guarantees a pipeline enforces, rather than relying on the stages' order or names.
import {say} from './messages.ts'
import {guarantee, type GuaranteeName} from './names.ts'
import type {Context, Stage} from './pipeline.ts'

/**
 * What a reach stage gives once it has run: the entries are final, so a stage after it can't add one or a step. A
 * reach stage declares it in its `gives`, as `sealEntries()` does for one that calls it.
 */
export const ENTRIES_REACHED: GuaranteeName = guarantee('pipeline', 'entries-reached')

/**
 * A guarantee with a check: once a stage that gives it has run, `check` says whether its promise holds of the context,
 * and the run fails when it doesn't. Make one with {@link checked}, where it's cheap and meaningful.
 */
export interface Guarantee<Analysis, Step = never> {
  /** Its value: its extractor, `/guarantee/` and its name. */
  readonly name: GuaranteeName
  /** Whether its promise holds of the context, once a stage that gives it has run. */
  readonly check: (context: Context<Analysis, Step>) => boolean
}

/** `name`, checked by `check` once a stage that gives it has run (see {@link Guarantee}). */
export function checked<Analysis, Step = never>(
  name: GuaranteeName,
  check: (context: Context<Analysis, Step>) => boolean,
): Guarantee<Analysis, Step> {
  return Object.freeze({name, check})
}

/**
 * `given`, as a pipeline keeps it: its value, or its value and check as they are now, frozen, the check called on
 * `given`, so changing a guarantee object after a pipeline is made with it changes nothing the pipeline does.
 */
export function snapshot<Analysis, Step>(given: GuaranteeName | Guarantee<Analysis, Step>): GuaranteeName | Guarantee<Analysis, Step> {
  if (typeof given === 'string') {
    return given
  } else {
    const {name, check} = given
    return checked(name, (context: Context<Analysis, Step>) => check.call(given, context))
  }
}

/** The value of a guarantee a stage gives, with its check or without. */
export function valueOf<Analysis, Step>(given: GuaranteeName | Guarantee<Analysis, Step>): GuaranteeName {
  return typeof given === 'string' ? given : given.name
}

/**
 * The SDK contract's words for the first stage of `stages` that needs a guarantee no stage before it gives, in the
 * order they run, or `undefined` when each need is met.
 */
export function unmet<Analysis, Step>(stages: readonly Stage<Analysis, Step>[]): string | undefined {
  const gives = (stage: Stage<Analysis, Step>, need: string): boolean => (stage.gives ?? []).some(given => valueOf(given) === need)
  for (const [index, stage] of stages.entries()) {
    const need = (stage.needs ?? []).find(each => !stages.slice(0, index).some(earlier => gives(earlier, each)))
    if (need !== undefined) {
      const giver = stages.slice(index + 1).find(later => gives(later, need))
      return unmetNeed(stage, need, giver)
    }
  }
  return undefined
}

/** The SDK contract's words for `stage`'s `need`, which no stage before it gives, and `giver`, the first after it that does. */
function unmetNeed<Analysis, Step>(stage: Stage<Analysis, Step>, need: string, giver: Stage<Analysis, Step> | undefined): string {
  return giver
    ? say('guaranteeGivenLater', {stage: stage.name, guarantee: need, giver: giver.name})
    : say('guaranteeNotGiven', {stage: stage.name, guarantee: need})
}

/**
 * `stage`, in place of `replaced`: each guarantee it gives without a check keeps each check `replaced` declares of it,
 * all of which must hold, so a wrapper that skips the stage it wraps is still found out. Throws, with the SDK contract's
 * words, when it doesn't give each guarantee `replaced` gave. The stage's fields are kept as they are now, as a pipeline
 * keeps a stage it's made with, and `run` is called on it, so a stage that's an instance of a class keeps its `this`.
 */
export function kept<Analysis, Step>(replaced: Stage<Analysis, Step>, stage: Stage<Analysis, Step>): Stage<Analysis, Step> {
  const gives = new Set((stage.gives ?? []).map(valueOf))
  const dropped = (replaced.gives ?? []).map(valueOf).find(value => !gives.has(value))
  if (dropped !== undefined) {
    throw new Error(say('guaranteeDropped', {stage: stage.name, replaced: replaced.name, guarantee: dropped}))
  }
  const checks = (name: GuaranteeName): Guarantee<Analysis, Step>[] =>
    (replaced.gives ?? []).flatMap(given => (typeof given !== 'string' && given.name === name ? [given] : []))
  const keep = (given: GuaranteeName | Guarantee<Analysis, Step>): GuaranteeName | Guarantee<Analysis, Step> => {
    if (typeof given !== 'string') {
      return given
    }
    const held = checks(given)
    if (held.length === 0) {
      return given
    } else {
      return checked(given, (context: Context<Analysis, Step>) => held.every(each => each.check(context)))
    }
  }
  const {run} = stage
  return {
    name: stage.name,
    run: context => run.call(stage, context),
    gives: (stage.gives ?? []).map(keep),
    ...(stage.needs === undefined ? {} : {needs: stage.needs}),
  }
}

/**
 * What a pipeline does once `stage` has run over `context`: runs the check of each guarantee it gives that has one,
 * throwing with the SDK contract's words when one doesn't hold, then records the guarantees it gave. A library that
 * runs its stages itself, rather than through `Pipeline.run`, calls it after each.
 */
export function gave<Analysis, Step>(stage: Stage<Analysis, Step>, context: Context<Analysis, Step>): void {
  const gives = stage.gives ?? []
  for (const given of gives) {
    if (typeof given !== 'string' && !given.check(context)) {
      throw new Error(say('guaranteeBroken', {stage: stage.name, guarantee: given.name}))
    }
  }
  context.gave(gives.map(valueOf))
}
