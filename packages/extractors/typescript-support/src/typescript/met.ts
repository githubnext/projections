// Syntax first: the unresolved types rendering met, recorded once by name and place for the extraction, and handed to
// each collection in progress, so whoever renders a declaration learns what it met and marks it there.
import type ts from 'typescript'
import {unresolvedDeclaration, type Unresolved} from './unresolved.js'
import {UNRESOLVED_TEXT} from '../constants.js'

/** How an inferred implicit `any` is written, as TypeScript's declaration emit writes it. */
const IMPLICIT_ANY = 'any'

export class Met {
  /** Each type met, once by name and place. */
  readonly all = new Map<string, Unresolved>()
  /** What each `collect` and `capture` in progress has met, innermost last, and whether it collects while quiet. */
  readonly #collectors: {readonly items: Unresolved[]; readonly always: boolean}[] = []
  /** How many `quietly` renders are in progress: nothing is collected while one is, except by `capture`. */
  #quiet = 0
  #recorded = 0

  /** How many times an unresolved type has been recorded, so a renderer can tell whether a part it renders met one. */
  get recorded(): number {
    return this.#recorded
  }

  /** Record an unresolved type as met, without its marks: once by name and place, and in every collection in progress. */
  record({implicit: _implicit, ignored: _ignored, ...place}: Unresolved): void {
    this.all.set(`${place.file}:${place.line}:${place.name}`, place)
    this.#recorded += 1
    for (const collector of this.#collectors) if (this.#quiet === 0 || collector.always) collector.items.push(place)
  }

  /** Record a name a declaration writes that didn't resolve (`name`, as written), where it is written (`node`). */
  recordAt(node: ts.Node, name: string): void {
    const source = node.getSourceFile()
    this.record({name, file: source.fileName, line: source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1})
  }

  /**
   * Record what the innermost of the declarations being rendered (`frames`, outermost first) that writes a name that
   * didn't resolve writes (`namesIn`), as an inherited member's type is the base its class names; else, when none does,
   * the innermost's own type, which the checker couldn't infer. Returns what a type that didn't resolve is written as
   * where no declaration writes it: {@link UNRESOLVED_TEXT}. An inferred type the compiler gives `any` (`implicit`, an
   * index the type has no signature for) resolved to `any`: it is written so, and nothing is recorded. `reached` is told
   * the outermost frame it read, by its index.
   */
  declared(
    frames: readonly ts.Node[],
    namesIn: (node: ts.Node) => readonly Unresolved[],
    implicit: (node: ts.Node) => boolean,
    reached: (index: number) => void,
  ): string {
    const index = frames.findLastIndex(frame => namesIn(frame).length > 0)
    reached(Math.max(index, 0))
    const found = frames[index]
    const names = found && namesIn(found)
    const innermost = frames.at(-1)
    if (!names && innermost && implicit(innermost)) return IMPLICIT_ANY
    for (const item of names ?? [unresolvedDeclaration(innermost)]) this.record(item)
    return UNRESOLVED_TEXT
  }

  /**
   * `render()`'s result, with the unresolved types it met, each as often as it met it. `render` is handed the list as it
   * grows, so it can tell what each part of what it renders met.
   */
  collect<T>(render: (met: readonly Unresolved[]) => T): {value: T; unresolved: Unresolved[]} {
    return this.#collecting(render, false)
  }

  /** `collect`, collecting what `render` meets even inside `quietly`, to record again wherever it's reused. */
  capture<T>(render: () => T): {value: T; unresolved: Unresolved[]} {
    return this.#collecting(render, true)
  }

  #collecting<T>(render: (met: readonly Unresolved[]) => T, always: boolean): {value: T; unresolved: Unresolved[]} {
    const items: Unresolved[] = []
    const collector = {items, always}
    this.#collectors.push(collector)
    try {
      return {value: render(items), unresolved: items}
    } finally {
      this.#collectors.splice(this.#collectors.indexOf(collector), 1)
    }
  }

  /** `render()`, collecting nothing it meets: text rendered for comparison only, never shown as a declaration's. */
  quietly<T>(render: () => T): T {
    this.#quiet += 1
    try {
      return render()
    } finally {
      this.#quiet -= 1
    }
  }
}
