// What the renderer harness's jobs cost in runner-minutes, for `tools ci replay` (ci-replay.ts): a Linux shard its build,
// then its share of its project's tests, so a replay prices each layout of shards by its own shard count; the macOS
// shards their one build, once a run.
import type {Execution} from './ci-plan.ts'
import {ciPrices} from '../constants.ts'

/**
 * A shard of a project's whole harness suite, by its shard count (`m/n`, or empty when the project runs in one job, as
 * ci-browser.ts names it); undefined for any other browser job.
 */
export function harnessShard({project = '', shard = '', grepInvert}: Execution): number | undefined {
  const tests = ciPrices.harness.tests[project]
  const total = shard ? Number(shard.split('/')[1]) : 1
  if (grepInvert || tests === undefined || !(total > 0)) return undefined
  return ciPrices.harness.setup + tests / total
}

/** The macOS shards' one build (browser-macos-build): one more runner whenever any runs, none otherwise. */
export function macosBuild(checks: readonly Execution[]): {runners: number; minutes: number} {
  return checks.some(check => check.job === 'browser-macos') ? {runners: 1, minutes: ciPrices.macos.build} : {runners: 0, minutes: 0}
}
