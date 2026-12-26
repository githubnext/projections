import {expect, test} from '@playwright/test'
import {extraction, openRenderer} from '@githubnext/projections-renderer-harness/playwright'
import type {Extraction} from '@githubnext/projections-schemas'
import {platformIndex, signingKeys} from '../test/fixtures.mjs'

/** The line height of a row's text, CSS px (styles.css `.database-rowtext > *`). */
const lineHeight = 16
/** Frame widths around those where an index name is within the layout's measuring slack of its row (924 and 952 px). */
const widths = Array.from({length: 51}, (_, index) => 900 + index * 2)
/** Phone widths, where a long column name wraps on its card. */
const narrowWidths = Array.from({length: 11}, (_, index) => 360 + index * 4)

/** Each row's room under its last drawn line: its padding, the same in every row, or a line more where a line is blank. */
async function blankLines(renderer: Awaited<ReturnType<typeof openRenderer>>, width: number): Promise<string[]> {
  const rows = await renderer.frame.locator('.database-row[data-entity-id]').evaluateAll(nodes =>
    nodes.flatMap(node => {
      const bottoms = [...node.querySelectorAll('.database-line')].flatMap(line => [...line.getClientRects()].map(rect => rect.bottom))
      return bottoms.length
        ? [{id: node.getAttribute('data-entity-id') ?? '', under: node.getBoundingClientRect().bottom - Math.max(...bottoms)}]
        : []
    }),
  )
  const least = Math.min(...rows.map(row => row.under))
  return rows
    .filter(row => row.under - least > lineHeight / 2)
    .map(row => `${width} px: ${row.id} has ${Math.round(row.under)} px under its last line`)
}

test('a row is exactly as tall as the lines it draws: a wrapped index name never leaves a blank line', async ({page}) => {
  test.setTimeout(120_000)
  const before: Extraction = signingKeys({added: false})
  const after: Extraction = signingKeys({added: true})
  const problems: string[] = []
  for (const width of widths) {
    await page.setViewportSize({width, height: 700})
    const renderer = await openRenderer(page, {renderer: 'database', before, after, width, comparisonMode: 'diff', progress: 1})
    await renderer.measure('settle')
    problems.push(...(await blankLines(renderer, width)))
  }
  expect(problems).toEqual([])
})

test('an index name the row has room for stays on one line, at the width where it used to leave a blank line', async ({page}) => {
  const before: Extraction = signingKeys({added: false})
  const after: Extraction = signingKeys({added: true})
  await page.setViewportSize({width: 952, height: 700})
  const renderer = await openRenderer(page, {renderer: 'database', before, after, width: 952, comparisonMode: 'diff', progress: 1})
  await renderer.measure('settle')
  for (const column of ['account_id', 'inbox_id']) {
    const name = renderer.frame.locator(`[data-entity-id="index:index_member_identity_signing_keys_on_${column}"] code`)
    await expect(name.locator('.database-line')).toHaveCount(1)
  }
})

test('a wrapped column name keeps its short type on a line of its own, under it, as the row counts it', async ({page}) => {
  test.setTimeout(120_000)
  const name = 'notification_preference_delivery_channel_identifier'
  const schema = extraction(
    'database/v0',
    [
      {id: 'table:preferences', kind: 'table', label: 'preferences'},
      {id: `column:preferences.${name}`, kind: 'column', label: name, data: {type: 'int'}},
    ],
    [{id: 'contains:preferences.name', kind: 'contains', from: 'table:preferences', to: `column:preferences.${name}`}],
  )
  const problems: string[] = []
  for (const width of narrowWidths) {
    await page.setViewportSize({width, height: 400})
    const renderer = await openRenderer(page, {renderer: 'database', extraction: schema, width})
    await renderer.measure('settle')
    problems.push(...(await blankLines(renderer, width)))
    const row = renderer.frame.locator(`[data-entity-id="column:preferences.${name}"]`)
    const [nameBox, typeBox] = await Promise.all([row.locator('.entity-link').boundingBox(), row.locator('code').boundingBox()])
    if (nameBox && typeBox && typeBox.y < nameBox.y + nameBox.height - 1) {
      problems.push(`${width} px: the type sits beside the wrapped name`)
    }
  }
  expect(problems).toEqual([])
})

test("an index's columns change reads as its column list, the gained column marked in it", async ({page}) => {
  const before: Extraction = platformIndex({widened: false})
  const after: Extraction = platformIndex({widened: true})
  const renderer = await openRenderer(page, {renderer: 'database', before, after, comparisonMode: 'diff', progress: 1})
  const line = renderer.frame.locator('.database-change-line').filter({hasText: 'Columns changed'})
  await expect(line.locator('.database-list-change')).toHaveText(/^\(sort_path\)\s→ \(sort_path, (added )?\u2060?id\)$/u)
  await expect(line.locator('ins[data-change="added"]')).toContainText('id')
  // The column it kept is neither struck nor marked.
  await expect(line.locator('del')).toHaveCount(0)
  await expect(line.locator('[data-change]')).toHaveCount(1)
})

test("an index's column list with a long added column is drawn in the lines its change line counts, inside its slot", async ({page}) => {
  const long = 'organization_membership_invitation_acceptance_timestamp_identifier'
  const before: Extraction = platformIndex({widened: false})
  const after: Extraction = platformIndex({widened: true, column: long})
  const problems: string[] = []
  for (const width of narrowWidths) {
    await page.setViewportSize({width, height: 500})
    const renderer = await openRenderer(page, {renderer: 'database', before, after, width, comparisonMode: 'diff', progress: 1})
    await renderer.measure('settle')
    const line = renderer.frame.locator('.database-change-line').filter({hasText: 'Columns changed'})
    const [slot, list] = await Promise.all([line.boundingBox(), line.locator('.database-list-change').boundingBox()])
    if (slot && list && (list.y + list.height > slot.y + slot.height + 1 || list.x + list.width > slot.x + slot.width + 1)) {
      problems.push(`${width} px: the column list overflows its line`)
    }
    problems.push(...(await blankLines(renderer, width)))
  }
  expect(problems).toEqual([])
})
