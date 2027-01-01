// Presentations the checks share: what an untouched presentation measures is measured once, and loaded only when needed.
import type {CheckId, ProbeCall, StageState, StageSubject} from '../types.js'
import type {CheckDriver} from './catalog.js'
import {checkGroups} from './groups.js'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The check probe's measurements that only read the renderer's document. A probe call missing here (a click, focus,
 * an emulated hover, a ring measurement that finishes animations, a style swapped in to measure growth) counts as
 * changing what the stage shows, as do the driver's seeks, selections and hovers.
 */
const readOnly: ReadonlySet<ProbeCall> = new Set<ProbeCall>([
  'samples',
  'entities',
  'selectable',
  'affordances',
  'overflow',
  'legends',
  'selected',
  'hovered',
  'settle',
  'clipping',
  'covered',
  'identifiers',
  'statusText',
  'contentTop',
  'opening',
  'selectControls',
  'styles',
  'stageSurface',
  'stageInsets',
  'statusRoom',
  'cardInsets',
  'stageFrame',
  'revealTarget',
  'revealed',
  'footClear',
  'footTarget',
  'headerCounts',
  'accents',
  'dashes',
  'dashUnderlays',
  'frames',
  'insets',
  'labels',
  'pixels',
  'lines',
  'routes',
  'craft',
  'paneMarks',
  'textBreaks',
  'kindLines',
  'subjectIcons',
  'statusGlyphs',
  'labelLines',
  'textCuts',
  'viewport',
  'frameState',
  'offSystem',
])

/**
 * Cheap reads of a settled presentation's layout, each taken by a check of its own that loads a view, settles it and
 * reads it once: the text checks, card and stage insets, header counts, label centring. Their checks load the same
 * views (the diff, the extraction, each at full and phone width), and on a large document one load costs dozens of
 * times what all of these reads together do. So the first of them taken of a settled, untouched presentation takes the rest
 * with it (`sharingPresentations`), and a later check that only reads one of them there is answered without loading it
 * again. Each is the read of one check (the value), and a run takes along only the reads of the checks it runs.
 */
const settledReads: ReadonlyMap<ProbeCall, CheckId> = new Map<ProbeCall, CheckId>([
  ['textBreaks', 'text-breaks'],
  ['textCuts', 'wrap-before-cut'],
  ['kindLines', 'kind-lines'],
  ['subjectIcons', 'subject-icons'],
  ['statusGlyphs', 'status-glyphs'],
  ['labelLines', 'label-lines'],
  ['statusRoom', 'extraction-status'],
  ['cardInsets', 'card-insets'],
  ['contentTop', 'content-top'],
  ['identifiers', 'identifiers'],
  ['headerCounts', 'header-counts'],
  ['stageInsets', 'stage-insets'],
  ['labels', 'label-centering'],
])

/**
 * Read-only measurements of what a presentation paints once it has settled, which several checks take of the same
 * presentation and none polls: an untouched presentation's answer is kept and given again (see `sharingPresentations`).
 */
const snapshots: ReadonlySet<ProbeCall> = new Set<ProbeCall>([
  'samples',
  'entities',
  'selectable',
  'styles',
  'statusText',
  // The link routes and how they meet boundaries, which `link-routes` and `link-craft` both read in the same views.
  'routes',
  // The subtrees marked off the design system, which the runner lists for every look check (see `listingOffSystem`).
  'offSystem',
  ...settledReads.keys(),
])

type LoadOptions = Parameters<CheckDriver['load']>[1]

const answerKey = (call: ProbeCall, args: unknown) => `${call} ${JSON.stringify(args ?? null)}`

/** What one presentation answered while untouched: the state its load resolved with, and its snapshots once settled. */
interface Known {
  state: StageState
  /** Loaded in a fresh frame, not presented in a reused one (`reuse`). */
  fresh: boolean
  measured: Map<string, unknown>
}

/**
 * A driver that shares presentations between checks. Many checks open the same presentation (the diff at full width,
 * an unchanged comparison of After) and only measure it, and on a large document each load renders thousands of
 * elements again, and each `samples` reads them all.
 *
 * A presentation is one subject (the same documents) loaded with the same options. While nothing has acted on it since
 * it was loaded (only read-only measurements, `readOnly`), it is what a new load would paint, so:
 * - a load of what the stage already shows doesn't load it again;
 * - its snapshot measurements (`snapshots`), taken once it has settled, are kept, and a later load of it that only
 *   takes snapshots it already has (and settles) is answered from them without loading it at all. Anything else
 *   (another measurement, the stage's state, a wait, a seek, a selection, a hover) first loads it for real, as the
 *   check asked, and what that load answers replaces what was known.
 *
 * A presentation loaded into a reused frame (`reuse`) serves only another load that allows reuse; a fresh frame serves
 * either. The same pair of revisions is compared once, so checks that compare a revision with itself share it.
 */
export function sharingPresentations(driver: CheckDriver, checks?: readonly CheckId[]): CheckDriver {
  const along = [...settledReads].filter(([, check]) => !checks || checks.includes(check)).map(([call]) => call)
  // A look check's presentation lists its off-system subtrees after each measurement: kept with every snapshot, so a
  // look check answered from snapshots isn't loaded again only to list them.
  const offSystemAlong = !checks || checks.some(id => checkGroups[id] === 'look')
  const ids = new WeakMap<object, number>()
  let counted = 0
  const idOf = (value: object) => {
    let id = ids.get(value)
    if (id === undefined) ids.set(value, (id = ++counted))
    return id
  }
  const presentationKey = (subject: StageSubject, {reuse: _reuse, ...options}: LoadOptions) => {
    const documents =
      subject.mode === 'extraction'
        ? `extraction ${idOf(subject.extraction)}`
        : `comparison ${idOf(subject.before)} ${idOf(subject.after)} ${idOf(subject.comparison)}`
    const sorted = Object.entries(options).toSorted(([a], [b]) => (a < b ? -1 : 1))
    return `${documents} ${JSON.stringify(Object.fromEntries(sorted))}`
  }
  const known = new Map<string, Known>()
  /** The presentation the stage shows, untouched since it was loaded: in a fresh frame or not, settled since or not. */
  let shown: {key: string; fresh: boolean; settled: boolean} | undefined
  /** The presentation the last load asked for, when it was answered from what is known rather than loaded. */
  let wanted: {key: string; subject: StageSubject; options: LoadOptions; settle: boolean} | undefined

  const present = async (key: string, subject: StageSubject, options: LoadOptions): Promise<StageState> => {
    shown = undefined
    wanted = undefined
    // What an earlier load answered stands only until this one: a load that fails leaves nothing to answer from, and one
    // that succeeds is what later checks are answered from.
    known.delete(key)
    const state = await driver.load(subject, options)
    const fresh = !options.reuse
    known.set(key, {state: structuredClone(state), fresh, measured: new Map()})
    shown = {key, fresh, settled: false}
    return state
  }
  /**
   * Takes the reads the shown presentation hasn't answered yet (by default the settled reads of the run's checks,
   * `along`), for when they ask.
   */
  const readAlong = async (kept: Map<string, unknown>, reads: readonly ProbeCall[] = along) => {
    for (const other of reads) {
      const key = answerKey(other, undefined)
      if (kept.has(key)) continue
      try {
        kept.set(key, structuredClone(await driver.measure(other)))
      } catch {
        // Left to the check that asks for it, which measures it itself and reports what fails.
      }
    }
  }
  /** A real measurement of what the stage shows; a snapshot of a settled, untouched presentation is kept. */
  const measured = async <T>(call: ProbeCall, args?: unknown): Promise<T> => {
    if (!readOnly.has(call)) shown = undefined
    const result = await driver.measure<T>(call, args)
    if (!shown) return result
    if (call === 'settle') shown.settled = true
    if (!shown.settled || !snapshots.has(call)) return result
    const kept = known.get(shown.key)?.measured
    kept?.set(answerKey(call, args), structuredClone(result))
    if (kept && args === undefined && settledReads.has(call)) await readAlong(kept)
    if (kept && offSystemAlong && call !== 'offSystem') await readAlong(kept, ['offSystem'])
    return result
  }
  /** Loads what the last load asked for, if it was answered without loading, and settles it if the check did. */
  const materialize = async () => {
    if (!wanted) return
    const {key, subject, options, settle} = wanted
    await present(key, subject, options)
    if (settle) await measured('settle')
  }
  const touch = async () => {
    await materialize()
    shown = undefined
  }
  const comparisons = new WeakMap<object, WeakMap<object, ReturnType<CheckDriver['compare']>>>()
  return {
    ...driver,
    async load(subject, options) {
      const key = presentationKey(subject, options)
      const found = known.get(key)
      if (shown?.key === key && found && (shown.fresh || options.reuse)) {
        wanted = undefined
        return structuredClone(found.state)
      }
      if (found && (found.fresh || options.reuse)) {
        wanted = {key, subject, options, settle: false}
        return structuredClone(found.state)
      }
      return present(key, subject, options)
    },
    async seek(progress, options) {
      await touch()
      return driver.seek(progress, options)
    },
    async select(id) {
      await touch()
      return driver.select(id)
    },
    async hover(id) {
      await touch()
      return driver.hover(id)
    },
    ...(driver.action
      ? {
          async action(id: string) {
            await touch()
            return driver.action?.(id)
          },
        }
      : {}),
    ...(driver.filter
      ? {
          async filter(payload: FilterPayload) {
            await touch()
            return driver.filter?.(payload)
          },
        }
      : {}),
    async state() {
      await materialize()
      return driver.state()
    },
    // A check waits for something the presentation does after it paints (a legend or summary message): it waits once
    // the presentation is loaded, as it would have without sharing.
    async sleep(ms) {
      await materialize()
      return driver.sleep(ms)
    },
    async measure<T>(call: ProbeCall, args?: unknown): Promise<T> {
      const key = wanted?.key ?? shown?.key
      const kept = key === undefined ? undefined : known.get(key)?.measured.get(answerKey(call, args))
      let answer: {value: unknown} | undefined
      if (wanted && call === 'settle') {
        // Owed: paid if the presentation is loaded after all.
        wanted.settle = true
        answer = {value: undefined}
      } else if (kept !== undefined && snapshots.has(call) && (wanted ? wanted.settle : shown?.settled)) {
        answer = {value: structuredClone(kept)}
      }
      // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- A kept answer is the probe's own answer to this call.
      if (answer) return answer.value as T
      await materialize()
      return measured<T>(call, args)
    },
    compare(before, after) {
      let byAfter = comparisons.get(before)
      if (!byAfter) comparisons.set(before, (byAfter = new WeakMap()))
      let comparison = byAfter.get(after)
      if (!comparison) {
        comparison = driver.compare(before, after)
        byAfter.set(after, comparison)
        // A failed comparison is asked for again.
        comparison.catch(() => byAfter.delete(after))
      }
      return comparison
    },
  }
}
