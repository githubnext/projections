import {expect, test, type FrameLocator} from '@playwright/test'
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

/**
 * The share chart's total stays readable however small the stage draws the donut: the gallery's 1280-wide stage, a
 * carousel slide, a project page's figure and a phone. Its lines are on the type scale, never the view box's, and
 * stay in the hole: the noun and what the total was go first, then the total steps down a size.
 */
for (const scenario of ['checkout', 'gateway']) {
  for (const comparisonMode of ['diff', 'animated'] as const) {
    test(`${scenario} (share, ${comparisonMode}): the donut's total stays on the type scale and in its hole at any stage size`, async ({
      page,
    }) => {
      const inspector = harnessInspector()
      const sizes: readonly (readonly [number, number])[] = [
        [588, 600],
        [748, 520],
        [766, 606],
        [1100, 700],
        [390, 640],
      ]
      for (const [width, height] of sizes) {
        const stage = await openStage(page, inspector, {
          scenario: `code-statistics/${scenario}`,
          comparisonMode,
          options: {chart: 'share'},
          width,
          height,
        })
        await stage.measure('settle')
        const where = `${width}×${height}`
        const smallest = await smallestText(stage.frame)
        expect(smallest.size, `${where}: "${smallest.text}" is ${smallest.size.toFixed(1)}px`).toBeGreaterThanOrEqual(floor)
        const centre = await stage.frame.locator('.stat-centre').evaluate((element, holes) => {
          const donut = element.closest('.stat-rings, .stat-donut') ?? element
          const share = donut.classList.contains('stat-rings') ? holes.rings : holes.donut
          const diameter = donut.getBoundingClientRect().width * share
          const lines = [...element.children].filter(line => line.getClientRects().length)
          return {
            diameter,
            widest: Math.max(...lines.map(line => line.getBoundingClientRect().width)),
            tall: lines.reduce((sum, line) => sum + line.getBoundingClientRect().height, 0),
            total: lines.some(line => line.classList.contains('stat-centre-value')),
          }
        }, hole)
        expect(centre.total, `${where}: the total shows`).toBe(true)
        expect(centre.widest, `${where}: the widest line fits the ${centre.diameter.toFixed(0)}px hole`).toBeLessThanOrEqual(
          centre.diameter,
        )
        expect(centre.tall, `${where}: the lines fit the hole's height`).toBeLessThanOrEqual(centre.diameter)
      }
    })
  }
}
