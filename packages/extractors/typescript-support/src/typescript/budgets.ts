// The expansion budget's attempts: an unexported declaration's type is written out while it is short, and by its name
// once its expansion runs past the budget. A type an expansion names is often named again, from every declaration that
// uses it and from inside other expansions, and expanding it again each time grows exponentially with how deeply such
// types nest. So an expansion that ran past the budget is remembered, and the next attempt in the same place writes the
// name at once. What the first attempt met (an unresolved type, a file it names) is already recorded for the whole
// extraction, so nothing is lost by not expanding again.
//
// "The same place" is what an expansion's text can depend on besides the type: how deep it starts (the depth limit cuts
// a deeper one sooner, which can make it shorter or, by letting a type it names fit, longer) and the declaration being
// rendered (which names type parameters). One that named again a type around it, and so wrote that by name, depends on
// what's around it, and isn't remembered. The text is then exactly what expanding it again would give.
import type ts from 'typescript'
import type {Trail} from './text.js'
import {EXPANSION_BUDGET} from '../constants.js'

interface Attempt {
  /** What was being rendered around the expansion when it started. */
  readonly start: Trail
  /** Whether a type it cut short was one of those, so its length depends on them. */
  contextual: boolean
}

/** Where an expansion was attempted: the declaration being rendered and how deep it started, as `Budgets` keys it. */
type Place = string

export class Budgets {
  /** Expansions known to run past the budget: by type, the name that spells it, and where (`Place`). */
  readonly #over = new Map<ts.Type, Map<ts.Symbol, Set<Place>>>()
  /** Each declaration rendered, numbered, for `Place`s. */
  readonly #scopes = new Map<ts.Node | undefined, number>()
  /** The attempts in progress, outermost first. */
  readonly #attempts: Attempt[] = []

  /** Note a type cut short (written by name) where it recurred: every attempt it was around when it started depends on it. */
  cutAt(item: ts.Type | ts.Symbol): void {
    for (const attempt of this.#attempts) {
      if (attempt.start.has(item)) attempt.contextual = true
    }
  }

  /**
   * `value`, spelled by `named`, expanded by `expand` (with `seen` around it, inside the declaration `scope`) while the
   * text fits the budget, else by `name`: at once, without expanding, when it's known not to fit there.
   */
  attempt(value: ts.Type, named: ts.Symbol, seen: Trail, scope: ts.Node | undefined, expand: () => string, name: () => string): string {
    const place = this.#place(scope, seen)
    if (this.#over.get(value)?.get(named)?.has(place)) return name()
    const attempt: Attempt = {start: seen, contextual: false}
    this.#attempts.push(attempt)
    let expanded: string
    try {
      expanded = expand()
    } finally {
      this.#attempts.pop()
    }
    if (expanded.length <= EXPANSION_BUDGET) return expanded
    if (!attempt.contextual) this.#remember(value, named, place)
    return name()
  }

  /** Where an attempt is: the declaration being rendered, by its number here, and how deep it starts. */
  #place(scope: ts.Node | undefined, seen: Trail): Place {
    const known = this.#scopes.get(scope)
    const number = known ?? this.#scopes.size
    if (known === undefined) this.#scopes.set(scope, number)
    return `${number}:${seen.size}`
  }

  /** Remember that `value`, spelled by `named`, runs past the budget at `place`. */
  #remember(value: ts.Type, named: ts.Symbol, place: Place): void {
    const byName = this.#over.get(value) ?? new Map<ts.Symbol, Set<Place>>()
    const places = byName.get(named) ?? new Set<Place>()
    places.add(place)
    byName.set(named, places)
    this.#over.set(value, byName)
  }
}
