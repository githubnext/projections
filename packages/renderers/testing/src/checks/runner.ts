// Runs the checks against one subject.
import type {ComparisonMode} from '@githubnext/projections-renderer-sdk/protocol'
import type {CheckId, CheckResult, StageState, StageSubject} from '../types.js'
import {adviceChecks, checkTitles, allChecks, harnessOnlyChecks, ownCraftChecks, type CheckDriver, type CheckOptions} from './catalog.js'
import {defaultMaxEntities, defaultPhoneWidth, stageOverflowWidths} from '../constants.js'
import {Skip, Passed, progressModes, unanswered, type Settings, type Checks} from './support.js'
import {styleChecks} from './style.js'
import {comparisonChecks} from './comparison.js'
import {frameChecks} from './frame.js'
import {interactionChecks} from './interaction.js'
import {accentChecks} from './accents.js'
import {dashChecks} from './dashes.js'
import {edgeChecks} from './edges.js'
import {insetChecks} from './insets.js'
import {labelChecks} from './labels.js'
import {craftChecks} from './craft.js'
import {surfaceChecks} from './surfaces.js'
import {textChecks} from './text.js'
import {sharingPresentations} from './presentations.js'

/** The comparison modes a renderer declared, in preference order (the SDK's default when it declares none). */
export function declaredModes(state: Pick<StageState, 'capabilities'>): readonly ComparisonMode[] {
  const modes = state.capabilities?.comparisonModes
  return modes !== undefined && modes.length > 0 ? modes : progressModes
}

/**
 * The checks a run runs, in order: those `checks` names, else every one but, for a built-in renderer, the checks of its
 * own craft (`ownCraftChecks`), which its harness holds it to.
 */
export function selectedChecks(options: Pick<CheckOptions, 'checks' | 'builtInRenderer'>): readonly CheckId[] {
  if (options.checks) return options.checks
  const defaults = allChecks.filter(id => !harnessOnlyChecks.includes(id))
  return options.builtInRenderer === true ? defaults.filter(id => !ownCraftChecks.includes(id)) : defaults
}

const run: Checks = {
  ...styleChecks,
  ...comparisonChecks,
  ...interactionChecks,
  ...frameChecks,
  ...accentChecks,
  ...dashChecks,
  ...edgeChecks,
  ...insetChecks,
  ...labelChecks,
  ...textChecks,
  ...craftChecks,
  ...surfaceChecks,
}

/**
 * What a check that threw found: a pass or skip it ended with; `inconclusive` when the renderer document didn't answer
 * a measurement in time (`ProbeUnanswered`), which says nothing about the renderer; else a failure.
 */
function thrownOutcome(error: unknown): Pick<CheckResult, 'status' | 'details'> {
  if (error instanceof Passed) return {status: 'pass', details: error.details}
  if (error instanceof Skip) return {status: 'skip', details: [error.message]}
  const message = error instanceof Error ? error.message : String(error)
  if (unanswered(error)) return {status: 'inconclusive', details: [message]}
  return {status: 'fail', details: [message]}
}

/**
 * Runs the checks in order against one subject. A failure to load or measure fails that check, not the run. The checks
 * share presentations (`sharingPresentations`): a presentation one check loaded and only read is measured once, and
 * loaded again only when a check acts on it.
 */
export async function runChecks(stage: CheckDriver, subject: StageSubject, options: CheckOptions = {}): Promise<CheckResult[]> {
  const unknown = (options.checks ?? []).filter(id => !(allChecks as readonly string[]).includes(id))
  if (unknown.length) throw new Error(`No renderer check is named ${unknown.join(', ')}; the checks are ${allChecks.join(', ')}`)
  const driver = sharingPresentations(stage, selectedChecks(options))
  const results: CheckResult[] = []
  let modes: readonly ComparisonMode[] = progressModes
  const loading = Date.now()
  try {
    modes = declaredModes(await driver.load(subject, {progress: 1}))
  } catch {
    // Each check loads again and reports the failure itself.
  }
  options.onLoaded?.(Date.now() - loading)
  const settings: Settings = {
    maxEntities: options.maxEntities ?? defaultMaxEntities,
    phoneWidth: options.phoneWidth ?? defaultPhoneWidth,
    stageWidths: options.stageWidths ?? stageOverflowWidths,
    modes,
    rendererOptions: options.rendererOptions ?? {},
  }
  for (const id of selectedChecks(options)) {
    options.onStart?.(id)
    const started = Date.now()
    let result: CheckResult
    try {
      const findings = await run[id](driver, subject, settings)
      const failures = Array.isArray(findings) ? findings : findings.details
      // An advisory check advises, but on what it finds binding (`Binding`).
      const found = adviceChecks.includes(id) && Array.isArray(findings) ? 'advice' : 'fail'
      result = {id, title: checkTitles[id], status: failures.length ? found : 'pass', details: failures, durationMs: 0}
    } catch (error) {
      result = {id, title: checkTitles[id], ...thrownOutcome(error), durationMs: 0}
    }
    result.durationMs = Date.now() - started
    results.push(result)
    options.onResult?.(result)
  }
  return results
}
