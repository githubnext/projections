// What a CI plan's checks cost in runner-minutes, for `tools ci replay` (ci-replay.ts): each check's measured price
// (`ciPrices` in constants.ts), the renderer harness's shards by their layout and the macOS shards' one build
// (ci-harness-price.ts), and in Chromium alone the suites' Chromium prices.
import type {Execution} from './ci-plan.ts'
import {harnessShard, macosBuild, macosShard, type MacosBuild} from './ci-harness-price.ts'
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

export function price(checks: readonly Execution[], build: MacosBuild = 'shared'): Priced {
  const priced: Priced = {runners: 0, minutes: 0, macos: 0, checks: checks.map(canonical).toSorted(), unpriced: []}
  for (const check of checks) {
    let minutes: number | undefined
    if (check.shard !== undefined && check.job in PRICES.shards) minutes = PRICES.shards[check.job]
    else if (check.job === 'browser-macos') minutes = macosShard(check, build)
    else if (check.check === 'browser (rest)') {
      const suites = check.suites ?? []
      const prices = check.browsers === 'chromium' ? PRICES.rest.chromium : PRICES.rest.suites
      for (const suite of suites) if (!(suite in prices)) priced.unpriced.push(`browser (rest): ${suite}`)
      minutes = PRICES.rest.setup + suites.reduce((sum, suite) => sum + (prices[suite] ?? 0), 0)
    } else if (check.job === 'browser') {
      const suite = check.suites?.[0] ?? ''
      if (check.project) minutes = harnessShard(check) ?? (check.grepInvert ? PRICES.narrowed : PRICES.browser)[check.project]
      else if (check.browsers === 'chromium') minutes = PRICES.chromium[suite]
      else minutes = PRICES.browser[suite]
    } else minutes = PRICES.checks[check.check]
    if (minutes === undefined) priced.unpriced.push(check.check)
    priced.runners += 1
    priced.minutes += minutes ?? 0
    if (check.job === 'browser-macos' || check.with?.os?.startsWith('macos')) priced.macos += minutes ?? 0
  }
  const shared = macosBuild(checks, build)
  priced.runners += shared.checks.length
  priced.minutes += shared.minutes
  priced.macos += shared.minutes
  priced.checks = [...priced.checks, ...shared.checks.map(canonical)].toSorted()
  return priced
}
