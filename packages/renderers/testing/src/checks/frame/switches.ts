// A switch between the Changes scope and All, recorded frame by frame: what `scope-switch` reads items' moves from, and
// `link-shape` the routes drawn while they move.
import {changeContext, presentComparison, scopeRows} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonMode, FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {Skip, primaryMode, until} from '../support.js'
import type {CheckDriver} from '../catalog.js'
import type {MotionFrame, StageSubject} from '../../types.js'
import {motionFrame, motionQuietMs, motionRestTimeoutMs, motionStillFrames, scopeLandingTimeoutMs} from '../../constants.js'
import type {MotionQuiet} from '../../measure/motion.js'

const changesOnly: FilterPayload = {query: '', changesOnly: true, ids: null, scope: null}
const everything: FilterPayload = {query: '', changesOnly: false, ids: null, scope: null}

/** Both switches, in the order they are recorded from the Changes scope: each as a check says it, and the scope it sends. */
export const scopeSwitches = [
  ['from the Changes scope to All', everything],
  ['from All to the Changes scope', changesOnly],
] as const

/** A driver that can send the host's scope after a presentation opens. */
export type FilterDriver = CheckDriver & {filter: NonNullable<CheckDriver['filter']>}

/**
 * Presents `subject` in the Changes scope, settled, ready to record its switches (`recordSwitch`). Throws `Skip` when a
 * switch changes nothing: a single extraction, a comparison without changes, a renderer that ignores the scope, or a
 * driver that can't send it.
 */
export async function switchable(
  driver: CheckDriver,
  subject: StageSubject,
  modes: readonly ComparisonMode[],
): Promise<FilterDriver['filter']> {
  if (subject.mode !== 'comparison') throw new Skip('A single extraction has no Changes scope.')
  const {filter} = driver
  if (!filter) throw new Skip("The driver can't send the host's scope after a presentation opens.")
  const presented = presentComparison(subject.before, subject.after, subject.comparison)
  const {changes} = changeContext(scopeRows(presented), {before: subject.before, after: subject.after})
  if (!changes.size) throw new Skip('The comparison has no changes, so the Changes scope and All draw the same.')
  const loaded = await driver.load(subject, {progress: 1, ...motionFrame, ...primaryMode(subject, modes), filter: changesOnly})
  if (!loaded.capabilities?.changesScope) {
    throw new Skip('The renderer ignores the Changes scope (no `changesScope`), so switching it changes nothing.')
  }
  await driver.measure('settle')
  return filter
}

/** A switch's recording: each frame's items, and the view they were drawn in. */
export interface Recording {
  frames: MotionFrame[]
  viewport: {width: number; height: number}
}

/**
 * Records one switch to `filter`: the frames from the one before it until the new view has rested, with each routed
 * link's path data too when `routes` (`MotionFrame.routes`). Undefined when the new scope is still drawn busy after
 * `scopeLandingTimeoutMs`: a switch that never lands has no move to read.
 */
export async function recordSwitch(driver: FilterDriver, filter: FilterPayload, {routes = false} = {}): Promise<Recording | undefined> {
  await driver.measure('motionStart', {routes})
  await driver.filter(filter)
  // Read once the renderer has drawn the switch: a read before then would find the old scope idle.
  await driver.measure('motionFrames')
  // A scope laid out in the background is drawn busy until it arrives; the change starts then.
  const landed = await until(async () => !(await driver.measure<{waiting: boolean}>('frameState')).waiting, driver, scopeLandingTimeoutMs)
  if (!landed) {
    await driver.measure('motionRead')
    return undefined
  }
  await driver.measure('motionLanded')
  // Then until it has drawn nothing new for a while: a renderer that starts its move a little after the scope lands, or
  // pauses in it, is still moving within `motionQuietMs`; on a machine that draws few frames, a move steps on for more.
  const quiet = async () => {
    const {quietMs, stillFrames} = await driver.measure<MotionQuiet>('motionQuiet')
    return quietMs >= motionQuietMs && stillFrames >= motionStillFrames
  }
  await until(quiet, driver, motionRestTimeoutMs)
  return driver.measure<Recording>('motionRead')
}
