// What the renderer harness's jobs cost in runner-minutes, for `tools ci replay` (ci-replay.ts): a Linux shard its build,
// then its share of its project's tests, so a replay prices each layout of shards by its own shard count; the macOS
// shards their one build, once a run.
import {existsSync, readFileSync} from 'node:fs'
import {join} from 'node:path'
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

/** How a workflow builds for its browser jobs on one OS: once a run, in a job of its own, or in each job. */
export type SharedBuild = 'shared' | 'per shard'
/** How a workflow builds for its macOS shards: once a run, in browser-macos-build, or in each shard. */
export type MacosBuild = SharedBuild

/** A macOS shard (`browser-macos`), by how its workflow builds for it. */
export function macosShard({grepInvert}: Execution, build: MacosBuild): number {
  const prices = build === 'shared' ? ciPrices.macos : ciPrices.macos.perShard
  return grepInvert ? prices.narrowed : prices.full
}

/**
 * The macOS shards' one build (browser-macos-build), when the workflow shares one and any shard runs: an execution of
 * its own, so a replay compares it as it does any check, and its minutes.
 */
export function macosBuild(checks: readonly Execution[], build: MacosBuild): {checks: Execution[]; minutes: number} {
  const shared = build === 'shared' && checks.some(check => check.job === 'browser-macos')
  return shared
    ? {checks: [{check: 'browser-macos-build', job: 'browser-macos-build'}], minutes: ciPrices.macos.build}
    : {checks: [], minutes: 0}
}

/** Whether the workflow under `root` (.github/workflows/ci.yml) has a job of this ID. */
function hasJob(root: string, job: string): boolean {
  const workflow = join(root, '.github/workflows/ci.yml')
  return existsSync(workflow) && new RegExp(`^ {2}${job}:`, 'mu').test(readFileSync(workflow, 'utf8'))
}

/** How the workflow under `root` builds for its macOS shards: shared when it has the job that does. */
export function workflowMacosBuild(root: string): MacosBuild {
  return hasJob(root, 'browser-macos-build') ? 'shared' : 'per shard'
}

/** How the workflow under `root` builds for its Linux browser jobs: shared when it has `browser-build`. */
export function workflowLinuxBuild(root: string): SharedBuild {
  return hasJob(root, 'browser-build') ? 'shared' : 'per shard'
}

/** A Linux browser job's minutes, priced as a job that builds, when it tests the run's one build instead. */
export function linuxShard(minutes: number, build: SharedBuild): number {
  if (build === 'per shard') return minutes
  return Math.max(minutes - ciPrices.linux.saved, ciPrices.linux.floor)
}

/** The Linux browser jobs' one build (browser-build), when the workflow shares one and any browser job runs. */
export function linuxBuild(checks: readonly Execution[], build: SharedBuild): {checks: Execution[]; minutes: number} {
  const shared = build === 'shared' && checks.some(check => check.job === 'browser')
  return shared ? {checks: [{check: 'browser-build', job: 'browser-build'}], minutes: ciPrices.linux.build} : {checks: [], minutes: 0}
}
