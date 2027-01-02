import {expect, test, type Locator} from '@playwright/test'
import {controlFrames, frameMs, openRenderer, samples, viewChangeSteps} from '@githubnext/projections-renderer-harness/playwright'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
import type {FixturePair} from './fixtures.js'
import {arrowContacts, contactIssues} from './invariants/contacts.js'
import {measureEdges} from './invariants/edges.js'
import {measureFrame, type FrameMeasurement} from './invariants/frame.js'
import {depthLine, measureDepth} from './invariants/depth.js'
import {readDepth} from './invariants/depth-read.js'
import {knownFades, viewportOf} from './invariants/known-fades.js'
import {droppedEdges, scrubFailures, stackingFailures, type EdgeFrame, type StackedFrame} from './invariants/scrub.js'

/**
 * The items a frame draws in full: its cards and groups, and the items a card presents (`data-entity-aliases`) among
 * `items`, such as the cards a fold of mass changes stands for, which is no item itself.
 */
const ids = (frame: FrameMeasurement, items: ReadonlySet<string> = new Set()) =>
  [
    ...new Set([
      ...frame.cards.flatMap(card =>
        card.opacity > 0.999 ? [card.id, ...card.presents.filter(id => items.has(id))].filter(id => !id.startsWith('pk-mass:')) : [],
      ),
      ...frame.groups,
    ]),
  ].toSorted()

/** Staged-graph renderer names, all drawn by the graph package. */
const graphRenderers = new Set(['graph', 'graph-horizontal', 'dag', 'architecture', 'infrastructure'])

/**
 * A pair's scenario, as `known-fades.json` keys it: `<renderer package directory>/<id>` for one that draws a scenario of
 * its package's (`scenario`), and `kit/<its name in kebab case>` for one of the kit's own.
 */
export const scenarioOf = (pair: FixturePair) =>
  pair.scenario
    ? `${graphRenderers.has(pair.renderer) ? 'graph' : pair.renderer}/${pair.scenario}`
    : `kit/${pair.name
        .toLowerCase()
        .replaceAll(/[^a-z0-9]+/gu, '-')
        .replaceAll(/^-|-$/gu, '')}`

/**
 * Dense-scrub suite for staged graph-family renderers in the real host frame:
 * 1% steps from Before to After and back, plus 0.25% steps through the first
 * step window. Every painted frame must keep arrows attached (each
 * head's painted tip touching its card's painted border) and framing fixed; endpoints show exactly their revision with no change
 * decoration; each progress renders the same frame from either direction; and,
 * for a pair that draws no scenario of its package's, a relationship drawn in
 * full at both ends is drawn in full throughout, but for its known fades
 * (`known-fades.json`). Cards keep apart at rest (either end and every held
 * step), and each card is drawn at one depth with its links in every frame (`measureDepth`), across the comparison and
 * across scope switches (`scopeSwitchSuite`).
 */
export function scrubSuite(pairs: readonly FixturePair[]) {
  for (const pair of pairs) {
    test(`${pair.name}: dense scrubbing keeps staged motion coherent`, async ({page}) => {
      test.setTimeout(180_000)
      const renderer = await openRenderer(page, {renderer: pair.renderer, before: pair.before, after: pair.after, progress: 0})
      const root = renderer.frame.locator('.pk')
      const state = await renderer.state()
      // One graph bundle presents every staged-graph renderer name.
      expect(state.bundle).toBe(
        ['graph-horizontal', 'dag', 'architecture', 'infrastructure'].includes(pair.renderer) ? 'graph' : pair.renderer,
      )
      expect(state.steps.length, 'the renderer reports where a host may hold').toBeGreaterThan(0)
      expect(state.steps).toEqual(state.steps.toSorted((a, b) => a - b))

      const frames: (FrameMeasurement & EdgeFrame)[] = []
      await renderer.scrub(samples(100, {roundTrip: true}), async () => {
        const frame = await root.evaluate(measureFrame)
        frame.issues.push(...contactIssues(await root.evaluate(arrowContacts)))
        frame.issues.push(...measureDepth(await root.evaluate(readDepth)).map(issue => `depth: ${depthLine(issue)}`))
        frames.push({...frame, edges: await root.evaluate(measureEdges)})
      })
      const first = state.steps[0]!
      const fine = Array.from({length: 41}, (_, index) => Math.round((Math.max(0, first - 0.2) + index * 0.005) * 1e6) / 1e6).filter(
        value => value <= 1,
      )
      // Where a host may hold, as well as dense samples: cards rest there, apart.
      const held = state.steps.filter(step => step > 0 && step < 1)
      await renderer.scrub([...fine, ...held, ...fine.toReversed()], async () => {
        const frame = await root.evaluate(measureFrame)
        frame.issues.push(...contactIssues(await root.evaluate(arrowContacts)))
        frame.issues.push(...measureDepth(await root.evaluate(readDepth)).map(issue => `depth: ${depthLine(issue)}`))
        frames.push({...frame, edges: await root.evaluate(measureEdges)})
      })
      expect(scrubFailures(frames, state.steps)).toEqual([])
      // A pair that draws a scenario is checked for dropped relationships with every scenario (`fades.spec.ts` in the
      // harness), against the same list; one of its own is checked here.
      if (!pair.scenario) expect(droppedEdges(frames, knownFades(scenarioOf(pair), viewportOf(test.info().project.name)))).toEqual([])

      const at = (progress: number) => frames.find(frame => frame.progress === progress)!
      // Rows are identified by their after ID when a declared rename (previousIds) carries a before entity on.
      const renamed = new Map(pair.after.entities.flatMap(entity => (entity.previousIds ?? []).map(previous => [previous, entity.id])))
      const undrawn = new Set(pair.undrawn)
      const changedIds = (side: 'before' | 'after') =>
        pair[side].entities
          .map(entity => (side === 'before' ? (renamed.get(entity.id) ?? entity.id) : entity.id))
          .filter(id => !undrawn.has(id))
          .toSorted()
      const items = new Set([...changedIds('before'), ...changedIds('after')])
      expect(ids(at(0), items)).toEqual(changedIds('before'))
      expect(ids(at(1), items)).toEqual(changedIds('after'))
      expect(
        frames.some(frame => frame.decorated.length > 0),
        'changes are emphasized mid-transition',
      ).toBe(true)
    })
  }
  // File packing nests by design and lays out no scope of its own.
  scopeSwitchSuite(pairs.filter(pair => graphRenderers.has(pair.renderer)))
}

const changesScope: FilterPayload = {query: '', changesOnly: true, ids: null, scope: null}
const allScope: FilterPayload = {query: '', changesOnly: false, ids: null, scope: null}

/** Resolves once the renderer draws `payload`'s scope laid out: until a new scope's layout arrives, it is busy. */
async function scopeDrawn(root: Locator, payload: FilterPayload): Promise<void> {
  if (payload.changesOnly) await expect(root, 'the Changes scope is drawn').toHaveAttribute('data-scope', 'changes')
  else await expect(root, 'the All scope is drawn').not.toHaveAttribute('data-scope', 'changes')
  await expect(root.locator('.graph-scroll'), 'the scope is laid out').not.toHaveAttribute('aria-busy', 'true')
}

/** Resolves after two of the renderer frame's animation frames: whatever the last drawing scheduled has run. */
const settle = (root: Locator) =>
  root.evaluate(
    () =>
      new Promise<void>(resolve => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            resolve()
          })
        })
      }),
  )

/** Where a frame draws its cards on screen, to the pixel, and in what order: equal for two frames that look the same. */
const drawnAs = (frame: StackedFrame | undefined) => {
  const {left, top} = frame?.offset ?? {left: 0, top: 0}
  return JSON.stringify(
    frame?.cards.map(card => [
      card.key ?? card.id,
      card.order,
      Math.round(card.box.left + left),
      Math.round(card.box.top + top),
      Math.round(card.box.right + left),
      Math.round(card.box.bottom + top),
    ]),
  )
}

/** The comparison modes a scope switch is checked in: the animation, and the diff's union of both revisions. */
const comparisonModes = ['animated', 'diff'] as const

/**
 * Switching scope, Changes to All and back, at either end of the animated comparison and in the diff: every frame of the view change, stepped
 * by hand from the frame at rest before it to the one at rest after, keeps cards apart at rest and draws each card at
 * one depth with its links (`measureDepth`). Run on Chromium: the frames are stepped one at a time.
 */
export function scopeSwitchSuite(pairs: readonly FixturePair[]) {
  for (const [pair, mode] of pairs.flatMap(each => comparisonModes.map(comparison => [each, comparison] as const))) {
    test(`${pair.name}: a scope switch keeps cards apart at rest and each card at one depth with its links (${mode})`, async ({
      page,
    }, info) => {
      test.skip(!info.project.name.startsWith('chromium'), 'Steps the animation clock frame by frame: one engine is enough.')
      test.setTimeout(180_000)
      await controlFrames(page)
      const renderer = await openRenderer(page, {
        renderer: pair.renderer,
        before: pair.before,
        after: pair.after,
        progress: 0,
        comparisonMode: mode,
      })
      const root = renderer.frame.locator('.pk')
      const failures: string[] = []
      // The diff draws one frame, the union of both revisions, whatever the progress.
      for (const progress of mode === 'diff' ? [1] : [0, 1]) {
        await renderer.seek(progress)
        await renderer.filter(changesScope)
        await scopeDrawn(root, changesScope)
        for (const [name, payload] of [
          ['Changes to All', allScope],
          ['All to Changes', changesScope],
        ] as const) {
          await settle(root)
          const label = (step: number) => `${name} at ${progress}, step ${step}`
          const frames: StackedFrame[] = [{...(await root.evaluate(measureFrame)), label: label(0)}]
          await root.evaluate(() => globalThis.frameClock?.manual(true))
          // Not awaited: the stage resolves once the renderer paints, which these steps drive.
          const sent = renderer.filter(payload)
          await scopeDrawn(root, payload)
          for (let step = 1; step <= viewChangeSteps; step += 1) {
            frames.push({...(await root.evaluate(measureFrame)), label: label(step)})
            failures.push(...measureDepth(await root.evaluate(readDepth)).map(issue => `${label(step)}: depth: ${depthLine(issue)}`))
            await root.evaluate((_, ms) => globalThis.frameClock?.step(ms), frameMs)
          }
          await root.evaluate(() => globalThis.frameClock?.manual(false))
          await sent
          await settle(root)
          frames.push({...(await root.evaluate(measureFrame)), label: label(viewChangeSteps + 1)})
          // At rest: the frame before the switch, and every frame once the drawing has landed where it settles.
          const settled = drawnAs(frames.at(-1))
          failures.push(...stackingFailures(frames, (frame, index) => index === 0 || drawnAs(frame) === settled))
        }
      }
      expect(failures).toEqual([])
    })
  }
}

/** Selection round trip: clicking a card reports it, and a host selection marks it. */
export function selectionSuite(pair: FixturePair, id: string) {
  test(`${pair.name}: selection is reported to and accepted from the host`, async ({page}) => {
    const renderer = await openRenderer(page, {renderer: pair.renderer, before: pair.before, after: pair.after, progress: 1})
    const card = renderer.frame.locator(`[data-entity-id="${id}"]`).first()
    await card.click()
    await expect.poll(async () => (await renderer.state()).selections.at(-1)).toBe(id)
    await renderer.select(null)
    await expect(renderer.frame.locator('.selected')).toHaveCount(0)
    await renderer.select(id)
    await expect(renderer.frame.locator(`.selected[data-entity-id="${id}"]`)).toHaveCount(1)
  })
}
