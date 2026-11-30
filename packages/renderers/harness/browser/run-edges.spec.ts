import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'
import {scenarios} from './scenarios.js'

/**
 * A change run's edge (`pk-region-run`) is one stroke on every side it draws: no side heavier than another, so a run
 * reads as one outline, mid-list or at a frame's edge. Neither its edge nor its own shadow draws one side apart from the
 * others (a shadow offset to one side draws that side alone, a bar), and every side it draws as its own border (a
 * row's rule, a column's divider) is the kit's stroke. A selected row's accent bar is the selection's, not the run's.
 */
/** Each run, described, whose edge isn't one stroke on every side it draws, and how. */
function uneven(body: HTMLElement): string[] {
  // Each shadow's offsets (its first two lengths), split at the commas between shadows.
  const offsets = (shadows: string) =>
    shadows === 'none'
      ? []
      : shadows
          .split(/,(?![^(]*\))/u)
          .map(shadow => (shadow.replaceAll(/\([^)]*\)/gu, '').match(/-?[\d.]+px/gu) ?? []).slice(0, 2).map(Number.parseFloat))
  const found: string[] = []
  for (const run of body.querySelectorAll('.pk-region-run[data-change]:not(.selected)')) {
    const own = getComputedStyle(run)
    for (const [where, shadows] of [
      ['edge', getComputedStyle(run, '::before').boxShadow],
      ['own shadow', own.boxShadow],
    ] as const) {
      if (offsets(shadows).some(offset => offset.some(value => Math.abs(value) > 0.01))) {
        found.push(`${run.tagName.toLowerCase()}: its ${where} draws one side (${shadows})`)
      }
    }
    // A side drawn as a visible border is the kit's stroke.
    const stroke = Number.parseFloat(own.getPropertyValue('--stroke'))
    for (const side of ['top', 'right', 'bottom', 'left']) {
      const width = Number.parseFloat(own.getPropertyValue(`border-${side}-width`))
      const style = own.getPropertyValue(`border-${side}-style`)
      if (style !== 'none' && style !== 'hidden' && width > 0 && Math.abs(width - stroke) > 0.01) {
        found.push(`${run.tagName.toLowerCase()}: its ${side} border is ${width}px, not the stroke's ${stroke}px`)
      }
    }
  }
  return [...new Set(found)]
}

for (const {key} of scenarios) {
  test(`${key}: change runs are edged evenly on every side`, async ({page}, info) => {
    test.skip(info.project.name !== 'chromium-desktop', 'Computed styles are the same in every engine.')
    const stage = await openStage(page, harnessInspector(), {scenario: key, progress: 1, comparisonMode: 'diff', highlighting: 1})
    await stage.measure('settle')
    expect(await stage.frame.locator('body').evaluate(uneven)).toEqual([])
  })
}

test('the check finds a side drawn heavier than the others: a thicker divider, or a bar on one side', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'Computed styles are the same in every engine.')
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'text-diff/cli-output-release',
    progress: 1,
    comparisonMode: 'diff',
    highlighting: 1,
  })
  await stage.measure('settle')
  const check = () => stage.frame.locator('body').evaluate(uneven)
  expect(await check()).toEqual([])
  const style = (css: string) =>
    stage.frame.locator('head').evaluate((head, text) => {
      const element = document.createElement('style')
      element.textContent = text
      head.append(element)
    }, css)
  await style('.pk .pk-region-run[data-change] { border-left: 2px solid var(--pk-region-line) !important }')
  expect((await check()).some(line => line.includes('left border is 2px'))).toBe(true)
  await stage.frame.locator('head style:last-child').evaluate(element => element.remove())
  await style(
    '.pk .pk-region-run[data-change]::before { box-shadow: 0 0 0 2px var(--pk-region-edge-color), inset 1px 0 0 0 var(--pk-region-edge-color) !important }',
  )
  expect((await check()).some(line => line.includes('its edge draws one side'))).toBe(true)
})
