// Reading an alignment's steps (align.ts): with their items, or in a line diff's order.
import type {AlignStep} from './align.js'

/** An alignment step with its item: one both sequences keep or `before` alone has (from `before`), or one `after` adds. */
export interface AlignedItem<T> {
  /** `same` for an item both sequences keep, `removed` for one only `before` has, `added` for one only `after` has. */
  op: AlignStep['op']
  /** The item, from `before` unless it was added. */
  item: T
}

/** An alignment's steps with their items (`AlignedItem`), for a caller that reads the items rather than their indices. */
export function alignedItems<T>(before: readonly T[], after: readonly T[], steps: readonly AlignStep[]): AlignedItem<T>[] {
  return steps.flatMap(step => {
    const items = step.op === 'added' ? after.slice(step.after, step.after + 1) : before.slice(step.before, step.before + 1)
    return items.map(item => ({op: step.op, item}))
  })
}

/**
 * Steps with each run of changes (the steps between two `same` ones) reordered to its removals, then its additions:
 * the conventional reading order of a line diff.
 */
export function removalsFirst(steps: readonly AlignStep[]): AlignStep[] {
  const result: AlignStep[] = []
  let removed: AlignStep[] = []
  let added: AlignStep[] = []
  const flush = () => {
    result.push(...removed, ...added)
    removed = []
    added = []
  }
  for (const step of steps) {
    if (step.op === 'removed') removed.push(step)
    else if (step.op === 'added') added.push(step)
    else {
      flush()
      result.push(step)
    }
  }
  flush()
  return result
}
