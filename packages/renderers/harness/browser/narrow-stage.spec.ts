import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * Compact examples open with all of them in view across a stage as narrow as a gallery's, beside its list of examples
 * and its notes: 748 by 800, at a 1440 px window. A renderer that chooses its layout's direction (the GitHub Actions
 * one runs left to right as github.com draws a run, where that fits) chooses one that fits across at the readable
 * floor there, rather than opening at the floor with its first stages past the stage's left edge. So, in the diff and
 * at either end (Before and After), nothing scrolls sideways and no text is drawn below the floor. `opens-fitted` lets
 * a view open at the floor and scroll either way; these scenarios promise more.
 */
const cases = ['github-actions/delivery']

const stage = {width: 748, height: 800}

/** The kit's text floor (`openingFloorPx`), less the opening check's rounding tolerance. */
const floorPx = 7.95

for (const key of cases) {
  test(`${key}: opens across a narrow stage at a readable size, with nothing to scroll sideways`, async ({page}, info) => {
    test.skip(info.project.name !== 'chromium-desktop', 'The stage is a fixed size; one engine measures it.')
    const presentations = [
      {name: 'the diff', comparisonMode: 'diff', progress: 1},
      {name: 'Before', comparisonMode: 'animated', progress: 0},
      {name: 'After', comparisonMode: 'animated', progress: 1},
    ] as const
    for (const {name, comparisonMode, progress} of presentations) {
      const opened = await openStage(page, harnessInspector(), {scenario: key, ...stage, progress, comparisonMode})
      const read = () =>
        opened.frame.locator('body').evaluate(() => {
          const sideways = [...new Set([document.scrollingElement, ...document.querySelectorAll('*')])]
            .filter((element): element is Element => {
              if (!element || element.scrollWidth <= element.clientWidth + 1) return false
              if (element === document.scrollingElement) return true
              return ['auto', 'scroll'].includes(getComputedStyle(element).overflowX)
            })
            .map(
              element =>
                `${element.tagName.toLowerCase()}.${[...element.classList].join('.')} ${element.scrollWidth}>${element.clientWidth}`,
            )
          // Each drawn text's size on screen: its font size at the scale its element is drawn at.
          let smallest = Number.POSITIVE_INFINITY
          const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
          for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            const text = node.parentElement
            if (!(text instanceof HTMLElement) || !node.textContent?.trim() || text.offsetWidth <= 1) continue
            const scale = text.getBoundingClientRect().width / text.offsetWidth
            smallest = Math.min(smallest, Number.parseFloat(getComputedStyle(text).fontSize) * scale)
          }
          return {sideways, smallest}
        })
      // A renderer may draw before its stage settles to the frame's size, so this waits for the fit.
      await expect.poll(async () => (await read()).sideways, {message: `${key}, ${name}, scrolls sideways`, timeout: 3000}).toEqual([])
      expect((await read()).smallest, `${key}, ${name}: no text below the floor`).toBeGreaterThanOrEqual(floorPx)
      await opened.iframe.screenshot({path: info.outputPath(`${key.replace('/', '--')}-${name.replace(' ', '-')}.png`)})
    }
  })
}
