import {isChanged} from '@githubnext/projections-renderer-kit'
import type {RendererControl} from '@githubnext/projections-renderer-sdk/protocol'
import type {Chip, HookItem, Item, PolicyItem, RuntimePolicyModel, SelectorItem, WorkloadItem} from './model.js'

/**
 * The host draws this in a comparison: whether the All scope lists unchanged rows or folds them. A definition presets
 * it (`presentation.rendererOptions: {"unchanged": "fold"}`) where a change is small beside its unchanged surroundings,
 * as on a stage too short to list both. The Changes scope already leaves unchanged rows out.
 */
export const unchangedControl: RendererControl = {
  id: 'unchanged',
  label: 'Unchanged rows',
  description: 'List unchanged agents, policies, workloads and hooks, or fold each run of them into one row',
  type: 'choice',
  group: 'rows',
  groupLabel: 'Rows',
  default: 'show',
  choices: [
    {value: 'show', label: 'Show'},
    {value: 'fold', label: 'Fold'},
  ],
}

const chipsChanged = (chips: readonly Chip[]) => chips.some(chip => chip.change !== 'unchanged')

/** Whether a row draws a change: its own, or a chip arriving or leaving inside it. */
export function rowChanged(item: Item | PolicyItem | WorkloadItem | SelectorItem): boolean {
  if (isChanged(item.row)) return true
  if ('scope' in item && chipsChanged(item.scope)) return true
  if ('coveredBy' in item && chipsChanged(item.coveredBy)) return true
  return 'chips' in item && chipsChanged(item.chips)
}

/** Whether a hook's lane draws a change: the hook's own, or any of its probes' or rules'. */
export const laneChanged = (hook: HookItem) =>
  rowChanged(hook) || hook.probes.some(probe => rowChanged(probe) || probe.selectors.some(rowChanged))

/**
 * The IDs of every row and hook that changes, read from the diff's model (`buildModel` with side `diff`): a
 * side-by-side pane draws one revision, with no chip arriving or leaving, so folding by its own model would fold
 * a workload whose coverage changed in both panes. The diff places a probe by its after revision, so a hook in
 * either revision's placement (`panes`) that holds a changed probe or rule changes too: a probe that moves from one
 * hook to another keeps the hook it left drawn in the before pane.
 */
export function changedRows(diff: RuntimePolicyModel, panes: readonly RuntimePolicyModel[]): ReadonlySet<string> {
  const rows = [...diff.deployment, ...diff.policies, ...diff.workloads].filter(rowChanged)
  const hooks = diff.categories.flatMap(category => category.hooks)
  const changed = new Set([...rows, ...hooks.filter(laneChanged)].map(item => item.row.id))
  const parts = new Set(
    hooks
      .flatMap(hook => hook.probes.flatMap(probe => [probe, ...probe.selectors]))
      .filter(rowChanged)
      .map(item => item.row.id),
  )
  for (const hook of panes.flatMap(pane => pane.categories.flatMap(category => category.hooks))) {
    if (hook.probes.some(probe => parts.has(probe.row.id) || probe.selectors.some(rule => parts.has(rule.row.id)))) changed.add(hook.row.id)
  }
  return changed
}

export type Entry<T> = {type: 'item'; item: T} | {type: 'fold'; key: string; count: number; open: boolean}

/**
 * A list with each run of unchanged items folded into one entry, keyed by its first item, when `fold` is on; a run
 * `expanded` names is listed after its fold, open. A run shorter than `minimum` stays listed: a row's fold takes as
 * much room as the row, but a hook lane's takes much less.
 */
export function foldUnchanged<T extends Item>(
  items: readonly T[],
  changed: (item: T) => boolean,
  fold: boolean,
  expanded: ReadonlySet<string>,
  minimum: number,
): Entry<T>[] {
  if (!fold) return items.map(item => ({type: 'item', item}))
  const entries: Entry<T>[] = []
  let run: T[] = []
  const flush = () => {
    const [first] = run
    if (first && run.length >= minimum) {
      const key = first.row.id
      const open = expanded.has(key)
      entries.push({type: 'fold', key, count: run.length, open})
      if (open) for (const item of run) entries.push({type: 'item', item})
    } else for (const item of run) entries.push({type: 'item', item})
    run = []
  }
  for (const item of items) {
    if (changed(item)) {
      flush()
      entries.push({type: 'item', item})
    } else run.push(item)
  }
  flush()
  return entries
}
