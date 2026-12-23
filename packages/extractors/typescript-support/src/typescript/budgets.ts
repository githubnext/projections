// The expansion budget's attempts: an unexported declaration's type is written out while it is short, and by its name
// once its expansion runs past the budget. A type an expansion names is often named again, from every declaration that
// uses it and from inside other expansions, and expanding it again each time grows exponentially with how deeply such
// types nest. So an expansion that ran past the budget is remembered, and the next attempt in the same place writes the
// name at once. What the first attempt met is already recorded for the whole extraction, and the unresolved types it
// met are recorded again for the declaration rendered then (see `Met`), so nothing is lost by not expanding again.
//
// "The same place" is everything an expansion's text depends on besides the type:
// - how deep it starts: the depth limit cuts a deeper one sooner, which can make it shorter or, by letting a type it
//   names fit, longer;
// - the declaration being rendered and the type-parameter scopes around it, which name type parameters (`T`, `T#1`);
// - the types around it that it would name again, which it writes by name where they recur. So each attempt notes
//   every type it checks for that: one that found such a type around it isn't remembered, and a remembered one is
//   reused only where none of those it checked is around.
// The text is then exactly what expanding it again would give.
import type ts from 'typescript'
import type {Met} from './met.js'
import type {Trail} from './text.js'
import type {Unresolved} from './unresolved.js'
import {EXPANSION_BUDGET} from '../constants.js'

/** A type or declared symbol an expansion checks for among those around it. */
type Item = ts.Type | ts.Symbol

interface Attempt {
  /** What was being rendered around the expansion when it started. */
  readonly start: Trail
  /** Every type and symbol it checked for among those around it, to write by name where it recurs. */
  readonly checked: Set<Item>
  /** Whether one of them was around when it started, so its text depends on what's around it. */
  contextual: boolean
}

/** An expansion known to run past the budget: what it checked for around it, and the unresolved types it met. */
interface Over {
  readonly checked: ReadonlySet<Item>
  readonly unresolved: readonly Unresolved[]
}

/** Where an expansion was attempted: its declaration, type-parameter scopes and depth, as `Budgets.attempt` keys it. */
type Place = string

export class Budgets {
  /** Expansions known to run past the budget: by type, the name that spells it, and where, with what each checked. */
  readonly #over = new Map<ts.Type, Map<ts.Symbol, Map<Place, Over>>>()
  /** Each declaration and type-parameter symbol named in a `Place`, numbered. */
  readonly #numbers = new Map<ts.Node | ts.Symbol | undefined, number>()
  /** The attempts in progress, outermost first. */
  readonly #attempts: Attempt[] = []
  readonly #met: Met

  constructor(met: Met) {
    this.#met = met
  }

  /**
   * Whether `item` is among the types around (`trail`), so it is written by name where it recurs. Every attempt in
   * progress notes that its text depends on the answer.
   */
  has(trail: Trail, item: Item): boolean {
    const around = trail.has(item)
    for (const attempt of this.#attempts) {
      attempt.checked.add(item)
      if (around && attempt.start.has(item)) attempt.contextual = true
    }
    return around
  }

  /**
   * `value`, spelled by `named`, expanded by `expand` (with `seen` around it, inside the declaration `scope` and the
   * type-parameter scopes `parameters`) while the text fits the budget, else by `name`: at once, without expanding,
   * when it's known not to fit there.
   */
  attempt(
    value: ts.Type,
    named: ts.Symbol,
    seen: Trail,
    scope: ts.Node | undefined,
    parameters: readonly (readonly ts.Symbol[])[],
    expand: () => string,
    name: () => string,
  ): string {
    const place = this.#place(scope, parameters, seen)
    const known = this.#over.get(value)?.get(named)?.get(place)
    if (known && ![...seen].some(item => known.checked.has(item))) {
      // What the remembered attempt checked, the attempts around this one depend on too.
      for (const attempt of this.#attempts) for (const item of known.checked) attempt.checked.add(item)
      for (const item of known.unresolved) this.#met.record(item)
      return name()
    }
    const attempt: Attempt = {start: seen, checked: new Set(), contextual: false}
    this.#attempts.push(attempt)
    let expanded: {value: string; unresolved: Unresolved[]}
    try {
      expanded = this.#met.collect(expand)
    } finally {
      this.#attempts.pop()
    }
    if (expanded.value.length <= EXPANSION_BUDGET) return expanded.value
    if (!attempt.contextual) this.#remember(value, named, place, {checked: attempt.checked, unresolved: expanded.unresolved})
    return name()
  }

  /** A node's or symbol's number here. */
  #number(item: ts.Node | ts.Symbol | undefined): number {
    const known = this.#numbers.get(item)
    const number = known ?? this.#numbers.size
    if (known === undefined) this.#numbers.set(item, number)
    return number
  }

  /** Where an attempt is: the declaration rendered, the type-parameter scopes around it, and how deep it starts. */
  #place(scope: ts.Node | undefined, parameters: readonly (readonly ts.Symbol[])[], seen: Trail): Place {
    const scopes = parameters.map(symbols => symbols.map(symbol => this.#number(symbol)).join(',')).join('|')
    return `${this.#number(scope)}:${scopes}:${seen.size}`
  }

  /** Remember that `value`, spelled by `named`, runs past the budget at `place`, as `over` says. */
  #remember(value: ts.Type, named: ts.Symbol, place: Place, over: Over): void {
    const byName = this.#over.get(value) ?? new Map<ts.Symbol, Map<Place, Over>>()
    const places = byName.get(named) ?? new Map<Place, Over>()
    places.set(place, over)
    byName.set(named, places)
    this.#over.set(value, byName)
  }
}
