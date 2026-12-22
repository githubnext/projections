// What a CI plan's checks cost in runner-minutes, for `tools ci replay` (ci-replay.ts): each check's measured price
// (`ciPrices` in constants.ts), the renderer harness's shards by their layout, the browser jobs' one build on each OS
// (ci-harness-price.ts), and in Chromium alone the suites' Chromium prices.
import type {Execution} from './ci-plan.ts'
import {harnessShard, linuxBuild, linuxShard, macosBuild, macosShard, type MacosBuild, type SharedBuild} from './ci-harness-price.ts'
import {ciPrices} from '../constants.ts'

/** Runner-minutes per check, from `constants.ts`. */
export const PRICES = ciPrices

export interface Priced {
  runners: number
  minutes: number
  macos: number
  checks: string[]
  unpriced: string[]
}

/** JSON with object keys sorted, so two executions that differ only in key order compare equal. */
function canonical(value: unknown): string {
  return JSON.stringify(value, (_, item: unknown) =>
    typeof item === 'object' && item !== null && !Array.isArray(item)
      ? Object.fromEntries(Object.entries(item).toSorted(([a], [b]) => a.localeCompare(b)))
      : item,
  )
}

/** A check's runner-minutes, by the measured prices; undefined when it has none. */
function minutesOf(check: Execution, build: MacosBuild, unpriced: string[]): number | undefined {
  if (check.shard !== undefined && check.job in PRICES.shards) return PRICES.shards[check.job]
  if (check.job === 'browser-macos') return macosShard(check, build)
  if (check.check === 'browser (rest)') {
    const suites = check.suites ?? []
    const prices = check.browsers === 'chromium' ? PRICES.rest.chromium : PRICES.rest.suites
    for (const suite of suites) if (!(suite in prices)) unpriced.push(`browser (rest): ${suite}`)
    return PRICES.rest.setup + suites.reduce((sum, suite) => sum + (prices[suite] ?? 0), 0)
  }
  if (check.job !== 'browser') return PRICES.checks[check.check]
  const suite = check.suites?.[0] ?? ''
  if (check.project) return harnessShard(check) ?? (check.grepInvert ? PRICES.narrowed : PRICES.browser)[check.project]
  if (check.browsers === 'chromium') return PRICES.chromium[suite]
  return PRICES.browser[suite]
}

/**
 * What a plan's checks cost. `build` says how the workflow builds for the macOS shards and `linux` for the Linux
 * browser jobs: once a run (`shared`), whose build is a check of its own, or in each job.
 */
export function price(checks: readonly Execution[], build: MacosBuild = 'shared', linux: SharedBuild = 'per shard'): Priced {
  const priced: Priced = {runners: 0, minutes: 0, macos: 0, checks: checks.map(canonical).toSorted(), unpriced: []}
  for (const check of checks) {
    const measured = minutesOf(check, build, priced.unpriced)
    const minutes = measured === undefined || check.job !== 'browser' ? measured : linuxShard(measured, linux)
    if (minutes === undefined) priced.unpriced.push(check.check)
    priced.runners += 1
    priced.minutes += minutes ?? 0
    if (check.job === 'browser-macos' || check.with?.os?.startsWith('macos')) priced.macos += minutes ?? 0
  }
  const shared = macosBuild(checks, build)
  const linuxShared = linuxBuild(checks, linux)
  priced.runners += shared.checks.length + linuxShared.checks.length
  priced.minutes += shared.minutes + linuxShared.minutes
  priced.macos += shared.minutes
  priced.checks = [...priced.checks, ...[...shared.checks, ...linuxShared.checks].map(canonical)].toSorted()
  return priced
}
