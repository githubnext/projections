// Compare All: the folder's choice's pair compared for every projection that can run here, one job at a time, so every
// row and the badge say how much changed.
import type * as vscode from 'vscode'
import type {Lease} from '../backends.js'
import type {Definition} from '../projections/definitions.js'
import type {RevisionPair} from '../projections/pairs.js'
import type {Counted} from './changes.js'
import {countChanges} from './requests.js'
import {percentScale} from '../constants.ts'

type Runner = Awaited<ReturnType<Lease['current']>>

/** The projections Compare All compares: every one, or just `only`. */
export function runnable(projections: Definition[], only?: string): Definition[] {
  return only ? projections.filter(definition => definition.id === only) : projections
}

/** Counts `pair`'s changes for each projection in turn, until one is cancelled or `signal` aborts. */
export async function countAll({
  runner,
  pair,
  projections,
  signal,
  progress,
  at,
  counted,
}: {
  runner: Runner
  pair: RevisionPair
  projections: Definition[]
  signal: AbortSignal
  progress: vscode.Progress<{message?: string; increment?: number}> | undefined
  /** The `changes` generation and `HEAD` a count starts at. */
  at: () => Pick<Counted, 'generation' | 'head'>
  counted: (id: string, count: Counted) => void
}) {
  for (const definition of projections) {
    if (signal.aborted) return
    const started = at()
    progress?.report({message: definition.title ?? definition.id, increment: percentScale / Math.max(1, projections.length)})
    const outcome = await countChanges(runner, definition.id, pair, signal)
    if (!outcome) return
    counted(definition.id, {pair, ...started, ...outcome})
  }
}
