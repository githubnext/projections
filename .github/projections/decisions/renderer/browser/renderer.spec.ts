import {expect, expectScenarioToPass, openStage, scenarioKeys, test} from '@githubnext/projections-sdk/testing'
import {NO_RECORDS_SCENARIO, PHONE_WIDTH} from './constants.js'

// The built-in renderer checks on every scenario, and the card's own layout: every fact's value starts where its
// label does. `npm test` builds first.
test.use({projections: {fixtures: 'scenarios.json', renderers: '.'}})

for (const key of scenarioKeys('scenarios.json')) {
  test(`${key}: built-in renderer checks`, async ({page, inspector}) => {
    await expectScenarioToPass(page, inspector, key)
  })

  for (const width of [null, PHONE_WIDTH]) {
    test(`${key}: every fact's value starts at its label's left edge, at ${width ?? 'full'} width`, async ({page, inspector}) => {
      const stage = await openStage(page, inspector, {scenario: key, comparisonMode: 'diff', progress: 1})
      await stage.setWidth(width)
      const offsets = await stage.frame.locator('body').evaluate(body => {
        // The left of the first glyph a person sees in an element: its first non-blank text outside assistive text.
        const firstGlyph = (element: Element): number | undefined => {
          const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
          for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            const text = node.textContent ?? ''
            const at = text.search(/\S/u)
            if (at < 0 || node.parentElement?.closest('.sr-only')) continue
            const range = document.createRange()
            range.setStart(node, at)
            range.setEnd(node, at + 1)
            const box = range.getBoundingClientRect()
            if (box.width > 0) return box.left
          }
          return undefined
        }
        return [...body.querySelectorAll('.dc-body .pk-fact')].flatMap(fact => {
          const label = fact.querySelector(':scope > dt')
          const value = fact.querySelector(':scope > dd')
          const [from, to] = [label && firstGlyph(label), value && firstGlyph(value)]
          if (from === undefined || from === null || to === undefined || to === null) return []
          return [{label: label?.textContent ?? '', offset: Math.round((to - from) * 10) / 10}]
        })
      })
      // Every scenario with records draws facts, so an empty measurement means the selectors no longer find them.
      if (key.split('/').at(-1) !== NO_RECORDS_SCENARIO) expect(offsets.length).toBeGreaterThan(0)
      expect(offsets.filter(fact => Math.abs(fact.offset) > 0.5)).toEqual([])
    })
  }
}
