import {expect, test} from '@playwright/test'
import {openRenderer} from '@githubnext/projections-renderer-harness/playwright'
import type {Extraction} from '@githubnext/projections-schemas'
import {signingKeys} from '../test/fixtures.mjs'

/** The line height of a row's text, CSS px (styles.css `.database-rowtext > *`). */
const lineHeight = 16
/** Frame widths around those where an index name is within the layout's measuring slack of its row (924 and 952 px). */
const widths = Array.from({length: 51}, (_, index) => 900 + index * 2)

test('a row is exactly as tall as the lines it draws: a wrapped index name never leaves a blank line', async ({page}) => {
  test.setTimeout(120_000)
  const before: Extraction = signingKeys({added: false})
  const after: Extraction = signingKeys({added: true})
  const problems: string[] = []
  for (const width of widths) {
    await page.setViewportSize({width, height: 700})
    const renderer = await openRenderer(page, {renderer: 'database', before, after, width, comparisonMode: 'diff', progress: 1})
    await renderer.measure('settle')
    // The room under each row's last line: its padding, the same in every row, or a line more where a line is blank.
    const rows = await renderer.frame.locator('.database-row[data-entity-id]').evaluateAll(nodes =>
      nodes.flatMap(node => {
        const bottoms = [...node.querySelectorAll('.database-line')].flatMap(line => [...line.getClientRects()].map(rect => rect.bottom))
        return bottoms.length
          ? [{id: node.getAttribute('data-entity-id') ?? '', under: node.getBoundingClientRect().bottom - Math.max(...bottoms)}]
          : []
      }),
    )
    const least = Math.min(...rows.map(row => row.under))
    for (const row of rows) {
      if (row.under - least > lineHeight / 2) problems.push(`${width} px: ${row.id} has ${Math.round(row.under)} px under its last line`)
    }
  }
  expect(problems).toEqual([])
})
