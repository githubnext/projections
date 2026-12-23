import {readFileSync} from 'node:fs'
import {expect, test} from '@playwright/test'
import {atDensity} from '@githubnext/projections-renderer-testing/density'
import type {Extraction} from '@githubnext/projections-schemas'
import {harnessInspector, openRenderer} from '@githubnext/projections-renderer-harness/playwright'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {pipeline, type FixturePair} from '../../kit/browser/fixtures.js'
import {scrubSuite, selectionSuite} from '../../kit/browser/suite.js'
import {paneStatusSuite, statusSuite} from '../../kit/browser/status.js'

// Close-ups for review (SOURCE_DOT_SHOTS=<directory>) are taken at three times the size.
if (process.env.SOURCE_DOT_SHOTS) test.use(atDensity(3))

const isExtraction = (value: unknown): value is Extraction =>
  typeof value === 'object' && value !== null && 'entities' in value && 'relationships' in value

function fixture(name: string): Extraction {
  const value: unknown = JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
  if (!isExtraction(value)) throw new Error(`${name} is not an extraction`)
  return value
}

/** 22 jobs that all start on push, one traded for another: a layer that wraps into rows. */
const parallelJobs: FixturePair = {
  name: 'parallel-jobs',
  scenario: 'parallel-jobs',
  renderer: 'dag',
  before: fixture('parallel-jobs-before'),
  after: fixture('parallel-jobs-after'),
}

scrubSuite([pipeline(), parallelJobs])
selectionSuite(pipeline(), 'package')
statusSuite(pipeline())
paneStatusSuite(pipeline())

test('job names are monospace identifiers and kinds stay sans; no caption above the canvas', async ({page}) => {
  const {before, after} = pipeline()
  const renderer = await openRenderer(page, {renderer: 'dag', before, after, progress: 1})
  const measured = await renderer.measure<{count: number; proportional: string[]}>('identifiers')
  expect(measured.count).toBe(after.entities.length)
  expect(measured.proportional).toEqual([])
  await expect(renderer.frame.locator('.node-label:not([data-projections-identifier])')).toHaveCount(0)
  await expect(renderer.frame.locator('.node-kind[data-projections-identifier]')).toHaveCount(0)
  await expect(renderer.frame.locator('.domain-caption')).toHaveCount(0)
})

test("a relationship's junction dot takes its line's color while the relationship is hovered or selected", async ({page}, info) => {
  const stage = await openStage(page, harnessInspector(), {scenario: 'graph/release-workflow'})
  await stage.measure('settle')
  const junction = stage.frame.locator('.graph-junction').first()
  await expect(junction).toBeAttached()
  // A relationship through the junction: its route passes the junction's point.
  const id = await stage.frame.locator('svg.graph').evaluate(svg => {
    const dot = svg.querySelector<SVGCircleElement>('.graph-junction')!
    const [x, y] = [dot.cx.baseVal.value, dot.cy.baseVal.value]
    for (const path of svg.querySelectorAll<SVGPathElement>('.graph-link .graph-edge')) {
      const length = path.getTotalLength()
      for (let at = 0; at <= length; at += 0.5) {
        const point = path.getPointAtLength(at)
        if (Math.hypot(point.x - x, point.y - y) < 1) return path.closest('.graph-link')!.getAttribute('data-entity-id')!
      }
    }
    return ''
  })
  expect(id, 'a relationship passes the junction').not.toBe('')
  const colors = () =>
    stage.frame.locator('svg.graph').evaluate((svg, linkId) => {
      const line = svg.querySelector(`.graph-link[data-entity-id="${CSS.escape(linkId)}"] .graph-edge`)!
      const ring = svg.querySelector(`.graph-link-head[data-head-of="${CSS.escape(linkId)}"] .graph-junction-ring`)
      return {line: getComputedStyle(line).stroke, dot: ring ? getComputedStyle(ring).fill : 'none'}
    }, id)
  const resting = await colors()
  expect(resting.dot, 'at rest the copy is clear, so the junction shows its own color').toBe('rgba(0, 0, 0, 0)')
  for (const state of ['hover', 'selection'] as const) {
    await (state === 'hover' ? stage.hover(id) : stage.select(id))
    await expect.poll(async () => (await colors()).line, `${state}: the line takes the ring's color`).not.toBe(resting.line)
    // Close-ups for review: SOURCE_DOT_SHOTS=<directory>.
    if (process.env.SOURCE_DOT_SHOTS && state === 'hover') {
      const box = (await junction.boundingBox())!
      await page.screenshot({
        path: `${process.env.SOURCE_DOT_SHOTS}/graph-junction-${info.project.name}.png`,
        clip: {x: box.x - 80, y: box.y - 50, width: 160, height: 100},
      })
    }
    const {line, dot} = await colors()
    expect(dot, `${state}: the junction dot takes the line's color`).toBe(line)
    await (state === 'hover' ? stage.hover(null) : stage.select(null))
  }
})

/** Each card's centre, in layout units, by entity ID. */
async function centres(renderer: Awaited<ReturnType<typeof openRenderer>>) {
  return new Map(
    await renderer.frame.locator('.graph-node[data-entity-id]').evaluateAll(nodes =>
      nodes.map(node => {
        const [, x, y] = /translate\(([-\d.]+) ([-\d.]+)\)/u.exec(node.getAttribute('transform') ?? '') ?? []
        return [node.getAttribute('data-entity-id') ?? '', {x: Number(x), y: Number(y)}] as const
      }),
    ),
  )
}

test('22 parallel jobs wrap into rows six wide, each job in the same cell in both side-by-side panes', async ({page}) => {
  const {before, after} = parallelJobs
  const panes = []
  for (const pane of ['before', 'after'] as const) {
    const renderer = await openRenderer(page, {renderer: 'dag', before, after, progress: pane === 'before' ? 0 : 1, pane})
    await renderer.measure('settle')
    panes.push(await centres(renderer))
  }
  const [was, now] = panes
  if (!was || !now) throw new Error('both panes')
  const unwrapped = new Set(['push', 'check', 'compat', 'coverage', 'release'])
  for (const side of panes) {
    const jobs = [...side].filter(([id]) => !unwrapped.has(id)).map(([, centre]) => centre)
    expect(jobs).toHaveLength(22)
    expect(new Set(jobs.map(centre => Math.round(centre.y))).size, 'four rows').toBe(4)
    expect(new Set(jobs.map(centre => Math.round(centre.x))).size, 'six columns').toBe(6)
  }
  const kept = [...was.keys()].filter(id => now.has(id) && !unwrapped.has(id))
  expect(kept).toHaveLength(21)
  for (const id of kept) {
    const [from, to] = [was.get(id), now.get(id)]
    if (!from || !to) throw new Error(`${id} in both panes`)
    expect(Math.abs(to.x - from.x), `${id} keeps its column`).toBeLessThan(0.5)
    expect(Math.abs(to.y - from.y), `${id} keeps its row`).toBeLessThan(0.5)
  }
  // Both panes keep the union's cells: Python 3.14's tests arrive in a cell of their own, and Python 3.9's leave theirs empty.
  const cells = new Set(
    [...was, ...now].filter(([id]) => !unwrapped.has(id)).map(([, centre]) => `${Math.round(centre.x)},${Math.round(centre.y)}`),
  )
  expect(now.get('test-py314')).not.toEqual(was.get('test-py39'))
  expect(cells.size, 'the 23 jobs of either revision, each in a cell of its own').toBe(23)
})
