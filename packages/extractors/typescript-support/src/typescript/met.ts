// Syntax first: the unresolved types rendering met, recorded once by name and place for the extraction, and handed to
// each collection in progress, so whoever renders a declaration learns what it met and marks it there.
import type ts from 'typescript'
import {unresolvedDeclaration, type Unresolved} from './unresolved.js'
import {UNRESOLVED_TEXT} from '../constants.js'

export class Met {
  /** Each type met, once by name and place. */
  readonly all = new Map<string, Unresolved>()
  /** What each `collect` in progress has met, innermost last. */
  readonly #collectors: Unresolved[][] = []
  /** How many `quietly` renders are in progress: nothing is collected while one is. */
  #quiet = 0

  /** Record an unresolved type as met, without its marks: once by name and place, and in every collection in progress. */
  record({implicit: _implicit, ignored: _ignored, ...place}: Unresolved): void {
    this.all.set(`${place.file}:${place.line}:${place.name}`, place)
    if (this.#quiet === 0) for (const collector of this.#collectors) collector.push(place)
  }

  /** Record a name a declaration writes that didn't resolve (`name`, as written), where it is written (`node`). */
  recordAt(node: ts.Node, name: string): void {
    const source = node.getSourceFile()
    this.record({name, file: source.fileName, line: source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1})
  }

  /**
   * Record what the declaration being rendered (`innermost`) writes that didn't resolve (`namesIn`), else, when it
   * writes no such name, its own type, which the checker couldn't infer. What a type that didn't resolve is written as
   * where the declaration doesn't write it: {@link UNRESOLVED_TEXT}.
   */
  declared(innermost: ts.Node | undefined, namesIn: (node: ts.Node) => readonly Unresolved[]): string {
    const names = innermost ? namesIn(innermost) : []
    for (const item of names.length ? names : [unresolvedDeclaration(innermost)]) this.record(item)
    return UNRESOLVED_TEXT
  }

  /**
   * `render()`'s result, with the unresolved types it met, each as often as it met it. `render` is handed the list as it
   * grows, so it can tell what each part of what it renders met.
   */
  collect<T>(render: (met: readonly Unresolved[]) => T): {value: T; unresolved: Unresolved[]} {
    const collector: Unresolved[] = []
    this.#collectors.push(collector)
    try {
      return {value: render(collector), unresolved: collector}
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
