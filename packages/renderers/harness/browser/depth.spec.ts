import {expect, test, type Locator} from '@playwright/test'
import {mkdirSync, writeFileSync} from 'node:fs'
import {openStage, samples} from '@githubnext/projections-renderer-testing/playwright'
import type {FilterPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {controlFrames, frameMs, harnessInspector, viewChangeSteps} from '@githubnext/projections-renderer-harness/playwright'
import {depthKey, measureDepth, type DepthIssue} from '../../kit/browser/invariants/depth.js'
import {readDepth} from '../../kit/browser/invariants/depth-read.js'
import {scenarios} from './scenarios.js'

// Every scenario that draws links between cards, frame by frame, at a desktop's width and a phone's: a card and its
// links are drawn at one depth (`measureDepth`). Nothing of a link shows through a card drawn over its own card, and
// every visible end sits on its own card's edge, through the comparison's animation both ways and through each switch
// between the Changes scope and All, stepped one frame at a time, at either end of the animation and in the diff.

/** The widths checked, CSS px, with the height of the view at each: a desktop's and a phone's. */
const views = [
  {width: 1280, height: 800},
  {width: 390, height: 844},
] as const
/** How many steps the animation is scrubbed in, each way. */
const scrubSteps = 100
/** Least ms a switch waits for its scope to be laid out before stepping: a scope that draws the same never changes. */
const landingMs = 3000

const changes: FilterPayload = {query: '', changesOnly: true, ids: null, scope: null}
const all: FilterPayload = {query: '', changesOnly: false, ids: null, scope: null}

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

/** The drawing's layout (its `viewBox`) and whether it is busy laying out a new scope. */
const layoutOf = (root: Locator) =>
  root.evaluate(element => {
    const svg = element.querySelector('svg.graph')
    return `${svg?.getAttribute('viewBox') ?? ''} ${element.querySelector('[aria-busy="true"]') ? 'busy' : ''}`
  })

for (const {key} of scenarios) {
  for (const view of views) {
    test(`${key} at ${view.width}px: a card and its links are drawn at one depth in every frame`, async ({page}, info) => {
      test.skip(info.project.name !== 'chromium-desktop', 'Steps the animation clock frame by frame at set widths: one engine is enough.')
      test.setTimeout(300_000)
      await controlFrames(page)
      const stage = await openStage(page, harnessInspector(), {scenario: key, progress: 0, comparisonMode: 'animated', ...view})
      const root = stage.frame.locator('.pk').first()
      // Only a renderer that draws links between cards can draw one at another depth.
      if (!(await root.evaluate(element => element.querySelector('[data-projections-route][data-from][data-to]') !== null))) {
        const linked = await stage
          .seek(1)
          .then(() => root.evaluate(element => element.querySelector('[data-projections-route][data-from][data-to]') !== null))
        if (!linked) return
      }
      const found: {phase: string; frame: string; issue: DepthIssue}[] = []
      const read = async (phase: string, frame: string) => {
        for (const issue of measureDepth(await root.evaluate(readDepth))) found.push({phase, frame, issue})
      }
      const state = await stage.state()
      if (state.steps.length) {
        await stage.scrub(samples(scrubSteps, {roundTrip: true}), progress => read('animation', `progress ${progress}`))
      }
      for (const [mode, progress] of [
        ['animated', 0],
        ['animated', 1],
        ['diff', 1],
      ] as const) {
        if (mode === 'animated' && !state.steps.length && progress === 1) continue
        const at = await openStage(page, harnessInspector(), {scenario: key, progress, comparisonMode: mode, ...view})
        const frameRoot = at.frame.locator('.pk').first()
        await at.filter(changes)
        await settle(frameRoot)
        for (const [name, payload] of [
          ['Changes to All', all],
          ['All to Changes', changes],
        ] as const) {
          const phase = `${name} (${mode} at ${progress})`
          const before = await layoutOf(frameRoot)
          await frameRoot.evaluate(() => globalThis.frameClock?.manual(true))
          // Not awaited: the stage resolves once the renderer paints, which these steps drive.
          const sent = at.filter(payload)
          const started = Date.now()
          while (Date.now() - started < landingMs && (await layoutOf(frameRoot)) === before) await page.waitForTimeout(frameMs)
          for (let step = 0; step <= viewChangeSteps; step += 1) {
            for (const issue of measureDepth(await frameRoot.evaluate(readDepth))) found.push({phase, frame: `step ${step}`, issue})
            await frameRoot.evaluate((_, ms) => globalThis.frameClock?.step(ms), frameMs)
          }
          await frameRoot.evaluate(() => globalThis.frameClock?.manual(false))
          await sent
          await settle(frameRoot)
        }
      }
      const report = process.env.DEPTH_REPORT
      if (report) {
        mkdirSync(report, {recursive: true})
        writeFileSync(`${report}/${key.replace('/', '--')}-${view.width}.json`, JSON.stringify(found))
      }
      // Each issue once, with the first frame it is seen in, how many frames show it and, for an end, how far off it gets.
      const seen = new Map<string, {first: string; frames: number; most: number}>()
      for (const {phase, frame, issue} of found) {
        const line = `${phase}: ${depthKey(issue)}`
        const off = issue.kind === 'end' ? issue.distance : 0
        const known = seen.get(line)
        if (known) {
          known.frames += 1
          known.most = Math.max(known.most, off)
        } else seen.set(line, {first: frame, frames: 1, most: off})
      }
      const lines = [...seen].map(([line, {first, frames, most}]) => {
        const far = most ? `, up to ${most}px` : ''
        return `${line} (from ${first}, ${frames} frame${frames === 1 ? '' : 's'}${far})`
      })
      expect(lines).toEqual([])
    })
  }
}
