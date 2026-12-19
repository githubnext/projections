// What a shard of the renderer harness costs in runner-minutes, for `tools ci replay` (ci-replay.ts): its build, then its
// share of its project's tests, so a replay prices each layout of shards by its own shard count.
import type {Execution} from './ci-plan.ts'
import {ciPrices} from '../constants.ts'

/** A shard of a project's whole harness suite, by its shard count (`m/n`); undefined for any other browser job. */
export function harnessShard({project = '', shard = '', grepInvert}: Execution): number | undefined {
  const tests = ciPrices.harness.tests[project]
  const total = Number(shard.split('/')[1])
  if (grepInvert || tests === undefined || !(total > 0)) return undefined
  return ciPrices.harness.setup + tests / total
}
