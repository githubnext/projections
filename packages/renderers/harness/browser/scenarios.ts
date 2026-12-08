import {existsSync, readFileSync, readdirSync} from 'node:fs'
import {scenarioKeys} from '@githubnext/projections-renderer-testing/playwright'
import {stressScenarios} from '../scripts/inspector.mjs'

const renderers = new URL('../../', import.meta.url)

/**
 * Scenarios too large for the specs that lay out every scenario many times over (`stressScenarios`). Only the built-in
 * checks (`checks.spec.ts`), which they exist to exercise, run them, in twice as many parts as other scenarios.
 */
export const stress = stressScenarios

/** Every built-in renderer scenario: its key, package directory and whether it names a custom comparator. */
export const everyScenario = readdirSync(renderers)
  .toSorted()
  .filter(name => existsSync(new URL(`${name}/scenarios.json`, renderers)))
  .flatMap(name => {
    const path = new URL(`${name}/scenarios.json`, renderers)
    const document = JSON.parse(readFileSync(path, 'utf8')) as {scenarios: {id: string; comparator?: {rules?: string}}[]}
    return scenarioKeys(path.pathname).map((key, index) => ({
      key,
      directory: name,
      customComparator: !!document.scenarios[index]?.comparator?.rules,
    }))
  })

/** Every built-in renderer scenario but the `stress` ones. */
export const scenarios = everyScenario.filter(({key}) => !stress.has(key))
