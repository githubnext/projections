import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * Compact examples open whole in a short, wide stage, as a slide in a carousel of examples shows them: 1056 by 540
 * (a 540 px stage is the shortest such a host draws a live slide in; it scales a shorter one down as a picture). A
 * slide can't be scrolled, so nothing in the renderer's document may scroll vertically there, in the diff or at either
 * end (Before and After). `opens-fitted` lets a large view open at the text floor and scroll; these scenarios promise more, so a card
 * that grows (a matrix laid out down the side instead of across, say) fails here rather than on a host's homepage.
 * The tallest is the API renderer's classified payments package (536 px): six declarations under one section header.
 */
const cases = ['github-actions/delivery', 'github-actions/build', 'dependency-injection/orders', 'api/typescript-payments-compatibility']

const stage = {width: 1056, height: 540}

for (const key of cases) {
  test(`${key}: opens whole in a short, wide stage, with nothing to scroll`, async ({page}, info) => {
    test.skip(info.project.name !== 'chromium-desktop', 'The stage is a fixed size; one engine measures it.')
    // The diff, then each end as a progress presentation draws it (Before at 0, After at 1); a diff never seeks.
    const presentations = [
      {name: 'the diff', comparisonMode: 'diff', progress: 1},
      {name: 'Before', comparisonMode: 'animated', progress: 0},
      {name: 'After', comparisonMode: 'animated', progress: 1},
    ] as const
    for (const {name, comparisonMode, progress} of presentations) {
      const opened = await openStage(page, harnessInspector(), {scenario: key, ...stage, progress, comparisonMode})
      const scrolling = () =>
        opened.frame.locator('body').evaluate(() =>
          [...new Set([document.scrollingElement, ...document.querySelectorAll('*')])]
            .filter((element): element is Element => {
              if (!element || element.scrollHeight <= element.clientHeight + 1) return false
              if (element === document.scrollingElement) return true
              return ['auto', 'scroll'].includes(getComputedStyle(element).overflowY)
            })
            .map(
              element =>
                `${element.tagName.toLowerCase()}.${[...element.classList].join('.')} ${element.scrollHeight}>${element.clientHeight}`,
            ),
        )
      // A renderer may draw before its stage settles to the frame's height, so this waits for the fit.
      await expect.poll(scrolling, {message: `${key}, ${name}, scrolls vertically`, timeout: 3000}).toEqual([])
      await opened.iframe.screenshot({path: info.outputPath(`${key.replace('/', '--')}-${name.replace(' ', '-')}.png`)})
    }
  })
}
