import {expect, test} from '@playwright/test'
import {openStage, samples} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'
import {measureCardBoxes, measureEdges} from '../../kit/browser/invariants/edges.js'
import {knownFades, viewportOf} from '../../kit/browser/invariants/known-fades.js'
import {droppedEdges, heldWithin, type EdgeFrame} from '../../kit/browser/invariants/scrub.js'
import {scenarios} from './scenarios.js'

// Every scenario's animation, scrubbed in 1% steps from Before to After and back, on a desktop and a phone: a
// relationship drawn in full between the same two cards at both ends is drawn in full throughout (`droppedEdges`), but
// for those `known-fades.json` lists and those passing a card on opposite sides (the kit's round-card exception). The same scenarios the kit-routing projection extracts, against the same list.
// One test per scenario, so each has its own time and its own page.
for (const {key} of scenarios) {
  test(`${key}: a relationship drawn at both ends stays drawn while the cards move`, async ({page}, info) => {
    test.skip(
      !info.project.name.startsWith('chromium'),
      'One engine scrubs: the transition draws routes from the same layouts in every engine.',
    )
    test.slow()
    const stage = await openStage(page, harnessInspector(), {scenario: key, progress: 0, comparisonMode: 'animated'})
    // A single extraction doesn't animate.
    const {steps} = await stage.state()
    if (!steps.length) return
    const root = stage.frame.locator('.pk')
    const frames: EdgeFrame[] = []
    await stage.scrub(samples(100, {roundTrip: true}), async progress => {
      // Where the layouts hold still (either end, and each step), where routes run and the cards they pass, for the
      // exception `passesRoundCard` names.
      const ends = [0, ...steps, 1].some(held => Math.abs(held - progress) < heldWithin)
      frames.push({
        progress,
        edges: await root.evaluate(measureEdges, ends),
        ...(ends ? {cardBoxes: await root.evaluate(measureCardBoxes)} : {}),
      })
    })
    expect(droppedEdges(frames, knownFades(key, viewportOf(info.project.name)))).toEqual([])
  })
}
