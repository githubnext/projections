import {readFileSync} from 'node:fs'
import {expect, test, type Page} from '@playwright/test'
import type {Extraction} from '@githubnext/projections-schemas'
import {compare, openRenderer, type RendererHandle} from '@githubnext/projections-renderer-harness/playwright'

const isExtraction = (value: unknown): value is Extraction =>
  typeof value === 'object' && value !== null && 'entities' in value && 'relationships' in value

/** The extractor's golden extraction of a fixture. */
function fixture(name: string): Extraction {
  const url = new URL(`../../../extractors/github-actions-jobs/tests/fixtures/${name}.expected.json`, import.meta.url)
  const value: unknown = JSON.parse(readFileSync(url, 'utf8'))
  if (!isExtraction(value)) throw new Error(`${name} is not an extraction`)
  return value
}

async function open(page: Page, before: Extraction, after: Extraction, mode: 'diff' | 'before' | 'after' | 'one') {
  if (mode === 'one') return openRenderer(page, {renderer: 'github-actions', extraction: after})
  const comparison = await compare(before, after)
  return openRenderer(page, {
    renderer: 'github-actions',
    before,
    after,
    comparison,
    ...(mode === 'diff'
      ? {comparisonMode: 'diff' as const}
      : {comparisonMode: 'side-by-side' as const, progress: mode === 'before' ? 0 : 1}),
  })
}

/** Every card's box: none overlaps another, and every arrow is drawn. */
async function layout(renderer: RendererHandle) {
  const read = await renderer.frame.locator('.gha-canvas').evaluate(canvas => ({
    cards: [...canvas.querySelectorAll<HTMLElement>('.gha-node')].map(node => {
      const box = node.getBoundingClientRect()
      return {
        id: node.dataset.ghaNode ?? '',
        top: box.top,
        bottom: box.bottom,
        left: box.left,
        right: box.right,
        hidden: getComputedStyle(node).visibility === 'hidden',
      }
    }),
    arrows: canvas.querySelectorAll('.gha-arrow').length,
  }))
  for (const [index, card] of read.cards.entries()) {
    expect(card.hidden, `${card.id} is placed`).toBe(false)
    for (const other of read.cards.slice(index + 1)) {
      const apart =
        card.right <= other.left + 0.5 || other.right <= card.left + 0.5 || card.bottom <= other.top + 0.5 || other.bottom <= card.top + 0.5
      expect(apart, `${card.id} overlaps ${other.id}`).toBe(true)
    }
  }
  return read
}

test('one revision draws the start, every job and the matrix as a grid of named runs', async ({page}) => {
  const errors: string[] = []
  page.on('pageerror', error => errors.push(error.message))
  const extraction = fixture('matrix/after')
  const renderer = await open(page, extraction, extraction, 'one')
  const read = await layout(renderer)
  expect(read.cards.map(card => card.id).toSorted()).toEqual(['job:analyze', 'job:build', 'trigger:on'])
  expect(read.arrows).toBe(2)
  const runs = renderer.frame.locator('[data-entity-id="job:build"] .gha-run')
  await expect(runs).toHaveCount(6)
  await expect(runs.first()).toHaveAttribute('title', 'Build on windows-latest for 10.0 TransparentCompiler')
  await expect(renderer.frame.locator('[data-entity-id="trigger:on"]')).toContainText('nightly')
  expect(errors).toEqual([])
})

test('the diff reads a matrix losing a dimension’s values as columns leaving, dashed', async ({page}) => {
  const renderer = await open(page, fixture('matrix/before'), fixture('matrix/after'), 'diff')
  await layout(renderer)
  const build = renderer.frame.locator('[data-entity-id="job:build"]')
  await expect(build.locator('thead .gha-axis-value[data-change="removed"]')).toHaveCount(4)
  await expect(build.locator('.gha-run[data-change="removed"]')).toHaveCount(12)
  await expect(build.locator('.gha-run:not([data-change])')).toHaveCount(6)
  const outline = await build
    .locator('.gha-run[data-change="removed"]')
    .first()
    .evaluate(cell => getComputedStyle(cell).outlineStyle)
  expect(outline).toBe('dashed')
  // Only removal is dashed: what stays, and an excluded gap, never is.
  const kept = await build
    .locator('.gha-run:not([data-change])')
    .first()
    .evaluate(cell => getComputedStyle(cell).outlineStyle)
  expect(kept).not.toBe('dashed')
})

test('a pipeline’s needs are arrows, and its diff marks the jobs and needs that arrive and leave', async ({page}) => {
  const renderer = await open(page, fixture('pipeline/before'), fixture('pipeline/after'), 'diff')
  const read = await layout(renderer)
  expect(read.cards).toHaveLength(10)
  await expect(renderer.frame.locator('[data-entity-id="job:sign"][data-change="added"]')).toHaveCount(1)
  await expect(renderer.frame.locator('.gha-arrow[data-change="removed"]')).toHaveCount(2)
  await expect(renderer.frame.locator('[data-entity-id="job:test"] .gha-vacant')).toHaveCount(1)
  await expect(renderer.frame.locator('[data-entity-id="job:build"] .gha-expression')).toContainText('fromJSON')
})

test('each side-by-side pane draws its own revision', async ({page}) => {
  const before = await open(page, fixture('pipeline/before'), fixture('pipeline/after'), 'before')
  expect((await layout(before)).cards).toHaveLength(8)
  const after = await open(page, fixture('pipeline/before'), fixture('pipeline/after'), 'after')
  expect((await layout(after)).cards).toHaveLength(10)
})
