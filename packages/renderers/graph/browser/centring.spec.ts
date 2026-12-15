import {readFileSync} from 'node:fs'
import {expect, test} from '@playwright/test'
import {openRenderer, type OpenRequest, type RendererHandle} from '@githubnext/projections-renderer-harness/playwright'
import type {Extraction} from '@githubnext/projections-schemas'

/**
 * A fitted graph that can focus items sits centred in the stage it shows: the footer strip floating over the stage's
 * foot is reserved from the start but blank until something is focused, so the gap above the highest card equals the
 * gap from the lowest card to the strip's bottom edge (the stage's visible foot), in a frame the host sizes to the
 * content and in one of a fixed height that the graph doesn't fill. Focusing a card shows the strip, still clear of
 * the drawing.
 */
const fillHeight = 900

const isExtraction = (value: unknown): value is Extraction =>
  typeof value === 'object' && value !== null && 'entities' in value && 'relationships' in value

function fixture(name: string): Extraction {
  const value: unknown = JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
  if (!isExtraction(value)) throw new Error(`${name} is not an extraction`)
  return value
}

/**
 * The gap above what the drawing draws (from the stage's top), below it (to the stage's visible foot: the strip's
 * bottom edge while it is blank, else its top edge) and from it to the strip's top edge, CSS px.
 */
function gaps(renderer: RendererHandle) {
  return renderer.frame.locator('.pk').evaluate(root => {
    const stage = root.querySelector('.graph-stage')?.getBoundingClientRect()
    const footer = root.querySelector('.graph-footer')
    const strip = footer?.getBoundingClientRect()
    const blank = footer?.hasAttribute('data-blank') ?? false
    // What the drawing draws: its cards, trays and routes, which reach past the cards.
    const shapes = [...root.querySelectorAll('svg.graph :is(rect, path, line, polyline, circle)')]
      .map(shape => shape.getBoundingClientRect())
      .filter(box => box.width > 0 || box.height > 0)
    const scroller = root.querySelector('.graph-scroll')
    const lowest = Math.max(...shapes.map(box => box.bottom))
    const foot = blank ? strip?.bottom : strip?.top
    return {
      above: Math.min(...shapes.map(box => box.top)) - (stage?.top ?? Number.NaN),
      below: (foot ?? Number.NaN) - lowest,
      clear: (strip?.top ?? Number.NaN) - lowest,
      blank,
      overflows: scroller !== null && scroller.scrollHeight > scroller.clientHeight + 1,
    }
  })
}

const subjects: {name: string; request: () => OpenRequest; fills?: false}[] = [
  {
    name: 'dependencies',
    request: () => ({renderer: 'dependencies', extraction: fixture('npm-workspace-v2')}),
  },
  {
    name: 'dependencies diff',
    request: () => ({
      renderer: 'dependencies',
      before: fixture('npm-workspace-v1'),
      after: fixture('npm-workspace-v2'),
      comparisonMode: 'diff',
    }),
  },
  {
    name: 'infrastructure diff',
    request: () => ({
      renderer: 'infrastructure',
      before: fixture('terraform-before'),
      after: fixture('terraform-after'),
      comparisonMode: 'diff',
    }),
    // Opens at the text floor in the fill frame, taller than it, and scrolls.
    fills: false,
  },
]

const frames = [
  {name: 'content-sized', height: undefined},
  {name: 'fill', height: fillHeight},
]

for (const subject of subjects) {
  for (const frame of frames.filter(each => each.height === undefined || subject.fills !== false)) {
    test(`${subject.name}, ${frame.name}: the unfocused graph is centred in the stage it shows`, async ({page}) => {
      const renderer = await openRenderer(page, {...subject.request(), ...(frame.height === undefined ? {} : {height: frame.height})})
      await expect(renderer.frame.locator('.graph-footer')).toBeAttached()
      await renderer.measure('settle')
      const unfocused = await gaps(renderer)
      expect(unfocused.blank).toBe(true)
      expect(unfocused.overflows).toBe(false)
      expect(Math.abs(unfocused.above - unfocused.below)).toBeLessThanOrEqual(1)
      // Focused, the strip shows over the stage's foot, clear of the drawing, which doesn't move.
      await renderer.frame.locator('.graph-node[data-entity-id]:not(.graph-group)').first().dispatchEvent('click')
      await expect(renderer.frame.locator('.graph-footer').getByRole('status')).not.toHaveText('')
      await renderer.measure('settle')
      const focused = await gaps(renderer)
      expect(focused.blank).toBe(false)
      expect(focused.above).toBeCloseTo(unfocused.above, 1)
      expect(focused.clear).toBeGreaterThanOrEqual(0)
    })
  }
}
