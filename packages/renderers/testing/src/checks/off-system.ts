// The subtrees marked off the design system that a look check passed by, listed with its result the same way for every
// look check (`lookChecks`).
import type {CheckResult, OffSystemSubtree, ProbeCall} from '../types.js'
import type {CheckDriver} from './catalog.js'
import {offSystemAttribute} from '../measure/off-system.js'

/** How a look check's result lists a subtree it passed by. */
export const offSystemNote = ({element, reason}: OffSystemSubtree): string =>
  `Exempt (${offSystemAttribute}): ${element}: ${reason || '(no reason given)'}`

/**
 * Probe calls after which nothing is listed: those that read nothing a look check could pass by, and a recording of
 * motion, which a probe call in the middle of would hold up (the presentation it records is listed when it's read).
 */
const listsNothing: ReadonlySet<ProbeCall> = new Set<ProbeCall>([
  'settle',
  'offSystem',
  'viewport',
  'frameState',
  'motionStart',
  'motionRead',
  'motionFrames',
  'motionStill',
  'motionLanded',
  'motionQuiet',
])

/**
 * A look check's driver, which lists the off-system subtrees of each presentation the check measures (probe call
 * `offSystem`), and those it has listed.
 */
export function listingOffSystem(driver: CheckDriver): {driver: CheckDriver; listed: () => string[]} {
  const listed = new Set<string>()
  return {
    driver: {
      ...driver,
      async measure<T>(call: ProbeCall, args?: unknown): Promise<T> {
        const result = await driver.measure<T>(call, args)
        if (!listsNothing.has(call)) {
          try {
            for (const subtree of await driver.measure<OffSystemSubtree[]>('offSystem')) listed.add(offSystemNote(subtree))
          } catch {
            // A probe that can't list them lists none; the check's own measurement stands.
          }
        }
        return result
      },
    },
    listed: () => [...listed],
  }
}

/**
 * A look check's result with the subtrees it passed by listed after what it found, so a review sees what was left out:
 * a check that passes with some passes and lists them, and one skipped for finding nothing it applies to (only marked
 * links, say) says what it passed by. An inconclusive check's measurements say nothing, so it lists none.
 */
export function withOffSystem(result: CheckResult, listed: readonly string[]): CheckResult {
  if (result.status === 'inconclusive') return result
  const details = [...result.details, ...listed.filter(note => !result.details.includes(note))]
  return {...result, details}
}
