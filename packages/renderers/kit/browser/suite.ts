import {expect, test} from '@playwright/test'
import {openRenderer, samples} from '@githubnext/projections-renderer-harness/playwright'
import type {FixturePair} from './fixtures.js'
import {arrowContacts, contactIssues} from './invariants/contacts.js'
import {measureCardBoxes, measureEdges} from './invariants/edges.js'
import {measureFrame, type FrameMeasurement} from './invariants/frame.js'
import {knownFades, viewportOf} from './invariants/known-fades.js'
import {droppedEdges, heldWithin, scrubFailures, type EdgeFrame} from './invariants/scrub.js'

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
 * step window. Every painted frame must keep cards apart, arrows attached (each
 * head's painted tip touching its card's painted border) and framing fixed; endpoints show exactly their revision with no change
 * decoration; each progress renders the same frame from either direction; and,
 * for a pair that draws no scenario of its package's, a relationship drawn in
 * full at both ends is drawn in full throughout, but for its known fades
 * (`known-fades.json`).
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
        // Where the layouts hold still (either end, and each step), for the exception `passesRoundCard` names.
        const ends = [0, ...state.steps, 1].some(held => Math.abs(held - frame.progress) < heldWithin)
        frames.push({
          ...frame,
          edges: await root.evaluate(measureEdges, ends),
          ...(ends ? {cardBoxes: await root.evaluate(measureCardBoxes)} : {}),
        })
      })
      const first = state.steps[0]!
      const fine = Array.from({length: 41}, (_, index) => Math.round((Math.max(0, first - 0.2) + index * 0.005) * 1e6) / 1e6).filter(
        value => value <= 1,
      )
      await renderer.scrub([...fine, ...fine.toReversed()], async () => {
        const frame = await root.evaluate(measureFrame)
        frame.issues.push(...contactIssues(await root.evaluate(arrowContacts)))
        frames.push({...frame, edges: await root.evaluate(measureEdges)})
      })
      expect(scrubFailures(frames)).toEqual([])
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
