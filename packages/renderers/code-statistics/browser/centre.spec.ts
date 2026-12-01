import {expect, test, type FrameLocator} from '@playwright/test'
import type {Extraction} from '@githubnext/projections-schemas'
import {loadPair} from '../test/fixtures.mjs'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/** The kit's text floor (`--projections-font-size-xs` is the smallest size on the type scale). */
const floor = 11.75

/** The donut's hole, as a share of its width: the paired rings' inner ring starts at radius 62, the share donut's at 74. */
const hole = {rings: (2 * 62) / 320, donut: (2 * 74) / 320}

/** Every drawn text's size as it reaches the screen: SVG text scaled with its view box, HTML with its transforms. */
function smallestText(frame: FrameLocator) {
  return frame.locator('body').evaluate(body => {
    let least = {size: Infinity, text: ''}
    const walker = document.createTreeWalker(body, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const element = node.parentElement
      if (!element || !node.textContent?.trim() || !element.getClientRects().length || element.closest('title, script, style')) continue
      let scale = 1
      if (element instanceof SVGTextContentElement) {
        const matrix = element.getScreenCTM()
        if (!matrix) continue
        scale = Math.hypot(matrix.a, matrix.b)
      }
      const size = Number.parseFloat(getComputedStyle(element).fontSize) * scale
      if (size < least.size) least = {size, text: node.textContent.trim().slice(0, 40)}
    }
    return least
  })
}

const gateway: {before: Extraction; after: Extraction} = loadPair('gateway')

/** The gateway's counts scaled, for totals as long as a hole shows whole (`997,050`) and longer (`1,196,460`). */
function scaled(extraction: Extraction, factor: number): Extraction {
  return {
    ...extraction,
    entities: extraction.entities.map(entity => ({
      ...entity,
      data: Object.fromEntries(
        Object.entries(entity.data ?? {}).map(([key, value]) => [key, typeof value === 'number' ? value * factor : value]),
      ),
    })),
  }
}

const subjects = {
  checkout: {scenario: 'code-statistics/checkout'},
  gateway: {scenario: 'code-statistics/gateway'},
  'gateway at 997,050 lines': {renderer: 'code-statistics', before: scaled(gateway.before, 25), after: scaled(gateway.after, 25)},
  'gateway at 1.2 million lines': {renderer: 'code-statistics', before: scaled(gateway.before, 30), after: scaled(gateway.after, 30)},
}

/**
 * The share chart's total stays readable however small the stage draws the donut: the gallery's 1280-wide stage, a
 * carousel slide, a project page's figure, a phone, and sizes between. Its lines are on the type scale, never the view
 * box's, and stay in the hole's circle: the noun and what the total was go first, then the total steps down a size,
 * then it shows compact, then, in a donut the list has squeezed below 7rem, not at all. A total of a million or more
 * always shows compact. The donut gives way before anything scrolls sideways.
 */
for (const [name, subject] of Object.entries(subjects)) {
  for (const comparisonMode of ['diff', 'animated'] as const) {
    test(`${name} (share, ${comparisonMode}): the donut's total stays on the type scale and in its hole at any stage size`, async ({
      page,
    }) => {
      const inspector = harnessInspector()
      const sizes: readonly (readonly [number, number])[] = [
        [530, 600],
        [548, 600],
        [588, 600],
        [640, 600],
        [700, 560],
        [748, 520],
        [766, 606],
        [820, 640],
        [900, 660],
        [1100, 700],
        [390, 640],
      ]
      for (const [width, height] of sizes) {
        const stage = await openStage(page, inspector, {...subject, comparisonMode, options: {chart: 'share'}, width, height})
        await stage.measure('settle')
        const where = `${width}×${height}`
        const smallest = await smallestText(stage.frame)
        expect(smallest.size, `${where}: "${smallest.text}" is ${smallest.size.toFixed(1)}px`).toBeGreaterThanOrEqual(floor)
        const outside = await stage.frame.locator('.stat-centre').evaluate((element, holes) => {
          const donut = element.closest('.stat-rings, .stat-donut') ?? element
          const drawing = (donut.querySelector('svg') ?? donut).getBoundingClientRect()
          const radius = (drawing.width * (donut.classList.contains('stat-rings') ? holes.rings : holes.donut)) / 2
          const [x, y] = [drawing.left + drawing.width / 2, drawing.top + drawing.height / 2]
          // Each line's corners, from the drawing's centre: all of them in the hole's circle.
          return [...element.querySelectorAll('span')]
            .filter(line => line.getClientRects().length > 0 && !line.querySelector('span'))
            .flatMap(line => {
              const box = line.getBoundingClientRect()
              const far = Math.max(
                ...[box.left, box.right].flatMap(left => [box.top, box.bottom].map(top => Math.hypot(left - x, top - y))),
              )
              return far > radius
                ? [`"${line.textContent}" reaches ${far.toFixed(1)}px from the centre of a ${radius.toFixed(1)}px hole`]
                : []
            })
        }, hole)
        expect(outside, where).toEqual([])
        // Beside the list, the donut gives way to it rather than push the share area wider than its stage. The layout
        // and the compact total's threshold (7rem) are read from the frame, not assumed.
        const layout = await stage.frame.locator('.statistics-share').evaluate(share => {
          const donut = (share.querySelector('.stat-rings, .stat-donut') ?? share).getBoundingClientRect()
          const list = (share.querySelector('.statistics-values') ?? share).getBoundingClientRect()
          const root = document.documentElement
          return {
            beside: list.left >= donut.right - 1,
            overflow: Math.max(share.scrollWidth - share.clientWidth, root.scrollWidth - root.clientWidth),
            holds: donut.width > 7 * Number.parseFloat(getComputedStyle(root).fontSize),
          }
        })
        if (layout.beside) expect(layout.overflow, `${where}: nothing scrolls sideways`).toBeLessThanOrEqual(1)
        // The total shows once while the hole can hold its compact form; below that the hole is empty.
        await expect(stage.frame.locator('.stat-centre-value:visible'), `${where}: the total shows, once`).toHaveCount(layout.holds ? 1 : 0)
      }
    })
  }
}
