import {readFileSync} from 'node:fs'
import {expect, test, type FrameLocator} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {Extraction} from '@githubnext/projections-schemas'
import {harnessInspector, openRenderer} from '@githubnext/projections-renderer-harness/playwright'
import {scenarios} from './scenarios.js'

/**
 * The kit's value transition rule (`transitionOnOneLine`): a card's changed detail, `old → new`, is one unit. Beside its
 * kind or on a line of its own, its old value, its arrow and its new value share a line, never broken at the arrow. Every
 * graph scenario's diff, with its summaries folded and with every package shown, on a phone and on a desktop.
 */
const graph = scenarios.filter(({directory}) => directory === 'graph').map(({key}) => key)
const presentations = [
  {width: 390, options: {}},
  {width: 1100, options: {}},
  {width: 390, options: {transitive: true}},
  {width: 1100, options: {transitive: true}},
]

/** Whether a parsed fixture is an extraction: a graph's entities and relationships. */
function isExtraction(value: unknown): value is Extraction {
  return typeof value === 'object' && value !== null && 'entities' in value && 'relationships' in value
}

/** Each drawn transition whose old value, arrow and new value don't share a line, by its card. */
function splitTransitions(frame: FrameLocator): Promise<string[]> {
  return frame.locator('body').evaluate(() => {
    const middle = (element: Element) => {
      const box = element.getBoundingClientRect()
      return {top: box.top, bottom: box.bottom}
    }
    const overlaps = (a: {top: number; bottom: number}, b: {top: number; bottom: number}) =>
      Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 2
    const split: string[] = []
    for (const card of document.querySelectorAll('[data-entity-id], [data-graph-synthetic]')) {
      for (const arrow of card.querySelectorAll('text.node-detail .pk-svg-arrow')) {
        const spans = [...card.querySelectorAll('text.node-detail tspan')]
        const at = spans.indexOf(arrow)
        const was = spans.slice(0, at).findLast(span => span.classList.contains('pk-svg-was'))
        const now = spans.slice(at + 1).find(span => span.classList.contains('pk-svg-now'))
        const name = card.getAttribute('data-entity-id') ?? card.getAttribute('data-graph-synthetic')
        if (!was || !now || !overlaps(middle(was), middle(arrow)) || !overlaps(middle(arrow), middle(now))) {
          split.push(`${name}: ${was?.textContent ?? '?'} / ${arrow.textContent}${now?.textContent ?? '?'}`)
        }
      }
    }
    return split
  })
}

test('every graph scenario sets each changed detail on one line, never broken at its arrow', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Layout of card text, once.')
  test.setTimeout(600_000)
  const found: string[] = []
  for (const key of graph) {
    for (const {width, options} of presentations) {
      const opened = await openStage(page, harnessInspector(), {
        scenario: key,
        width,
        height: 700,
        comparisonMode: 'diff',
        progress: 1,
        options,
      })
      await opened.measure('settle')
      for (const split of await splitTransitions(opened.frame)) found.push(`${key} at ${width}px ${JSON.stringify(options)}: ${split}`)
    }
  }
  expect(found).toEqual([])
})

test('a NuGet package with a dependent sets its version change on one line, every package shown', async ({page}) => {
  // The gallery's package-dependencies data, every transitive package shown: Microsoft.Extensions.DependencyInjection.
  // Abstractions reads `Package · +1 dependent` beside `8.0.2 → 9.0.0`.
  const fixture = (name: string): Extraction => {
    const parsed: unknown = JSON.parse(readFileSync(new URL(`../../graph/fixtures/${name}.json`, import.meta.url), 'utf8'))
    if (!isExtraction(parsed)) throw new Error(`${name} is no extraction`)
    return parsed
  }
  for (const width of [588, 1100]) {
    const renderer = await openRenderer(page, {
      renderer: 'dependencies',
      before: fixture('nuget-workbench-before'),
      after: fixture('nuget-workbench-after'),
      comparisonMode: 'diff',
      progress: 1,
      width,
      height: 700,
      options: {transitive: true},
    })
    await renderer.measure('settle')
    const card = renderer.frame.locator(
      '[data-entity-id="nuget-library:Workbench.Storage:net9.0:microsoft.extensions.dependencyinjection.abstractions"]',
    )
    await expect(card.locator('text.node-detail .pk-svg-arrow')).toHaveCount(1)
    expect(await splitTransitions(renderer.frame), `at ${width}px`).toEqual([])
  }
})
