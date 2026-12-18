// How routing judges a move: one shared score, and each pass's acceptance test written as a rule over it.

/**
 * What a move can make worse, in the order the guide ranks them (most harmful first). Each pass counts a term over its
 * own scope (the routes it moves, the routes sharing an end with them, a group of runs), but a term always means the
 * same harm:
 *
 * - `hidden`: lines hidden, a run lying on one drawn differently or a port given up for another's.
 * - `alike`: crossings between routes that share an end and are drawn alike, which read as one line crossing itself.
 * - `converging`: crossings between routes that share an end (into one card, or out of one).
 * - `crossings`: places where any routes cross.
 * - `close`: runs beside another's, within a track.
 * - `length`: how far a route strays from its straightest course, in layout units.
 */
export type Term = 'hidden' | 'alike' | 'converging' | 'crossings' | 'close' | 'length'

/** A move's score on some terms: lower is better on every one. */
export type Score<T extends Term = Term> = Readonly<Record<T, number>>

/**
 * One rank in a lexicographic comparison: a term, or a weighted sum of terms compared as one (a large weight makes one
 * of its term outweigh many of the next, though not every count, as a rank of its own would).
 */
export type Rank<T extends Term> = T | Weights<T>

/** Terms and their weights, in a sum compared as one rank. */
export type Weights<T extends Term> = readonly (readonly [term: T, weight: number])[]

/** One test a move must pass. Tests run in a rule's order and stop at the first that fails. */
export type Clause<T extends Term> =
  /** The term is zero after the move. */
  | {readonly test: 'none'; readonly term: T}
  /** The term is no higher after the move than before. */
  | {readonly test: 'noWorse'; readonly term: T}
  /**
   * The ranks, compared in order, are lower after the move: the first that differs decides. `length` decides as soon as
   * it is reached, lower by more than the comparison's slack.
   */
  | {readonly test: 'better'; readonly order: readonly Rank<T>[]}

/** A pass's acceptance test: clauses over the shared score, tested in order. */
export type Rule<T extends Term> = readonly Clause<T>[]

/**
 * A score after a move: each term a value, or a count made only when a clause needs it. Counting crosses routes, which
 * spends the polish budget (`RoutingContext.polishing`), so a rule counts no more than it must, in its own order.
 * `undefined` is a count the budget ran out on: the clause testing it fails.
 */
export type Measures<T extends Term> = Readonly<Record<T, number | undefined | (() => number | undefined)>>

export const none = <T extends Term>(term: T): Clause<T> => ({test: 'none', term})
export const noWorse = <T extends Term>(term: T): Clause<T> => ({test: 'noWorse', term})
export const better = <T extends Term>(...order: Rank<T>[]): Clause<T> => ({test: 'better', order})

/**
 * Whether a move passes `rule`, `before` its score before the move and `after` its measures since. With `slack`,
 * lengths within it of each other (`length`) are alike; a negative slack lets a length up to it longer pass.
 */
export function accepts<T extends Term>(rule: Rule<T>, before: Partial<Score<T>> | undefined, after: Measures<T>, slack = 0): boolean {
  const counted = new Map<T, number | undefined>()
  const value = (term: T): number | undefined => {
    if (!counted.has(term)) {
      const measure = after[term]
      counted.set(term, typeof measure === 'function' ? measure() : measure)
    }
    return counted.get(term)
  }
  const prior = (term: T): number => {
    const known = before?.[term]
    if (known === undefined) throw new Error(`No score before the move for "${term}".`)
    return known
  }
  return rule.every(clause => {
    if (clause.test === 'none') return value(clause.term) === 0
    if (clause.test === 'noWorse') {
      const now = value(clause.term)
      return now !== undefined && now <= prior(clause.term)
    }
    return before === undefined || ranksLower(clause.order, value, prior, slack)
  })
}

/** Whether the ranks, in order, are lower after than before (see `better`). */
function ranksLower<T extends Term>(
  order: readonly Rank<T>[],
  value: (term: T) => number | undefined,
  prior: (term: T) => number,
  slack: number,
): boolean {
  for (const rank of order) {
    const now = typeof rank === 'string' ? value(rank) : weighted(rank, value)
    const was = typeof rank === 'string' ? prior(rank) : weighted(rank, prior)
    if (now === undefined || was === undefined) return false
    if (rank === 'length') return now < was - slack
    if (now !== was) return now < was
  }
  return false
}

/** A weighted sum of terms; undefined when one of them couldn't be counted. */
function weighted<T extends Term>(weights: Weights<T>, value: (term: T) => number | undefined): number | undefined {
  let sum = 0
  for (const [term, weight] of weights) {
    const count = value(term)
    if (count === undefined) return undefined
    sum += weight * count
  }
  return sum
}

/**
 * What a move can make worse, most harmful first: the one order every comparison ranks by (see `ranked`). A hidden line
 * is worse than any crossing, which leaves both lines in sight; a crossing of routes drawn alike reads as one line
 * crossing itself; then crossings of routes sharing an end, any crossing, crowding and, last, length.
 */
export const harmOrder: readonly Term[] = ['hidden', 'alike', 'converging', 'crossings', 'close', 'length']

/** Lower on `terms`, ranked by `harmOrder` (whatever order they're given in): the one way a pass compares two moves. */
export function ranked<T extends Term>(...terms: T[]): Clause<T> {
  const given = new Set<Term>(terms)
  return better(...harmOrder.filter((term): term is T => given.has(term)))
}

/** A rule on the terms `T`, its clauses tested in order. */
const rule = <T extends Term>(...clauses: Clause<T>[]): Rule<T> => clauses

/** Whether a score is zero on every term: nothing left to improve. */
export function spotless(score: Partial<Score>): boolean {
  return Object.values(score).every(value => value === 0)
}

/**
 * Every pass's acceptance test, in one place: the same score, each pass's projection of it. Comparisons rank their
 * terms in `harmOrder` (`ranked`), but for those `outOfOrder` names; the limits (`none`, `noWorse`) say what a pass may
 * never make worse.
 */
export const acceptance = {
  /** `moveRun`: a run moves where its route crosses no more routes sharing an end with it. */
  moveRun: rule<'converging'>(noWorse('converging')),
  /**
   * `moveRun` with `alike`: no more routes sharing an end and drawn alike (crossing one drawn differently leaves both in
   * sight).
   */
  moveRunAlike: rule<'alike'>(noWorse('alike')),
  /** `stagger`, first: the pair no longer crosses. */
  untangled: rule<'converging'>(none('converging')),
  /** `stagger`, then: the other routes sharing an end cross no more, and both routes keep their ports (none hidden). */
  stagger: rule<'converging' | 'hidden'>(noWorse('converging'), none('hidden')),
  /** `untangleConverging`'s port swap: the pair crosses less often. */
  portSwap: rule<'converging'>(ranked('converging')),
  /**
   * `swapTrunks`: fewer crossings among the routes moved and those sharing an end with them, and no more hidden runs. It
   * never takes a move `harmOrder` ranks worse, but passes up one with fewer hidden runs and no fewer crossings; taking
   * those changes routes.
   */
  trunkSwap: rule<'converging' | 'hidden'>(ranked('converging'), noWorse('hidden')),
  /** `separateBundles`' order: fewer crossings of routes sharing an end, then fewer places where routes cross. */
  bundleOrder: rule<'converging' | 'crossings'>(ranked('converging', 'crossings')),
  /** `separateBundles`, runs drawn alike: placed, they cross no more routes sharing an end than before. */
  bundlePlacing: rule<'converging'>(noWorse('converging')),
  /** A corridor: alike, hidden, converging, close, then length (see `outOfOrder`). */
  corridor: rule<CorridorTerm>(better('alike', 'hidden', 'converging', 'close', 'length')),
  /** `unhide`: the route moved runs along none drawn differently. */
  unhide: rule<'hidden'>(none('hidden')),
}

/** The terms a corridor route is scored on (see `corridorAttempt`). */
export type CorridorTerm = 'alike' | 'hidden' | 'converging' | 'close' | 'length'

/**
 * The comparisons that don't yet rank in `harmOrder`, and why each stays as it is: ranking it in order changes routes,
 * which is a change of its own to review.
 */
export const outOfOrder: Readonly<Partial<Record<keyof typeof acceptance, string>>> = {
  corridor: 'Ranks a crossing of routes drawn alike above a hidden line; in order, corridors move on crowded graphs.',
}
