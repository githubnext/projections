import {mkdirSync} from 'node:fs'
import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector, openRenderer} from '@githubnext/projections-renderer-harness/playwright'
import type {Extraction} from '@githubnext/projections-schemas'

/**
 * Diff mode draws the union of both revisions once: no card overlaps
 * another, every changed row sits inside its card, and highlighting off
 * draws the same boxes. Set `PROJECTIONS_DIFF_SCREENSHOTS` to a directory to
 * save every comparison's diff in light and dark at the project's width.
 */
const comparisons = ['prisma-shop', 'django-library', 'organizations', 'cleanup', 'prisma-partners']
const shots = process.env.PROJECTIONS_DIFF_SCREENSHOTS

for (const name of comparisons) {
  test(`database diff: ${name} lays out both revisions without overlap`, async ({page}, info) => {
    const inspector = harnessInspector()
    for (const colorMode of ['light', 'dark'] as const) {
      const stage = await openStage(page, inspector, {scenario: `database/${name}`, comparisonMode: 'diff', colorMode})
      await stage.measure('settle')
      const drawn = () =>
        stage.frame.locator('.database-view').evaluate(view => {
          const box = (element: Element) => {
            const {x, y, width, height} = element.getBoundingClientRect()
            return {x, y, width, height}
          }
          return {
            cards: [...view.querySelectorAll('.database-table')].map(card => ({
              id: card.getAttribute('data-entity-id')!,
              ...box(card),
              rows: [...card.querySelectorAll('.database-column')].map(box),
            })),
            summary: view.querySelectorAll('.pk-diff-summary').length,
          }
        })
      const shown = await drawn()
      expect(shown.summary, "no summary line: the host's summary bar counts the comparison").toBe(0)
      for (const [index, card] of shown.cards.entries()) {
        for (const other of shown.cards.slice(index + 1)) {
          expect(
            card.x < other.x + other.width - 0.5 &&
              other.x < card.x + card.width - 0.5 &&
              card.y < other.y + other.height - 0.5 &&
              other.y < card.y + card.height - 0.5,
            `${card.id} overlaps ${other.id}`,
          ).toBe(false)
        }
        for (const row of card.rows) {
          expect(row.y + row.height, `a row of ${card.id} ends inside it`).toBeLessThanOrEqual(card.y + card.height + 0.5)
        }
      }
      // Highlighting off paints plainly in the same boxes.
      await stage.seek(1, {highlighting: 'off'})
      await stage.measure('settle')
      expect((await drawn()).cards.map(card => [card.id, card.width, card.height])).toEqual(
        shown.cards.map(card => [card.id, card.width, card.height]),
      )
      if (shots && info.project.name.startsWith('chromium')) {
        mkdirSync(shots, {recursive: true})
        await stage.seek(1, {highlighting: 1})
        await stage.measure('settle')
        const width = info.project.name.endsWith('mobile') ? 390 : 1440
        await stage.frame.locator('body').screenshot({path: `${shots}/database-${name}-${colorMode}-${width}.png`})
      }
    }
  })
}

/** A table of `columns` (no key, so they're listed by name): `added` sorts first. */
const cardOf = (columns: string[]): Extraction => ({
  protocolVersion: 0,
  schema: 'database/v0',
  entities: [
    {id: 'table:Ledger', kind: 'table', label: 'Ledger'},
    ...columns.map(column => ({id: `column:Ledger.${column}`, kind: 'column', label: column, data: {type: 'text'}})),
  ],
  relationships: columns.map(column => ({id: `contains:${column}`, kind: 'contains', from: 'table:Ledger', to: `column:Ledger.${column}`})),
})

/**
 * One line between a card's header and a changed first row: the row's change edge lies over the header's line, in the
 * change's hue, rather than under it beside a neutral one (the run's edges start at its border's top, not inside it).
 */
test("a changed first row draws its top edge over the header's line", async ({page}) => {
  const renderer = await openRenderer(page, {
    renderer: 'database',
    before: cardOf(['total']),
    after: cardOf(['added', 'total']),
    progress: 1,
    comparisonMode: 'diff',
  })
  await renderer.measure('settle')
  const row = renderer.frame.locator('.database-table > .pk-region-run[data-change="added"][data-first]')
  await expect(row).toHaveCount(1)
  const {edge, divider, y, x} = await row.evaluate(element => {
    // A color as a canvas paints it, in 8-bit sRGB.
    const context = document.createElement('canvas').getContext('2d', {willReadFrequently: true})
    const resolve = (value: string) => {
      const probe = document.createElement('i')
      probe.style.color = value
      element.append(probe)
      const color = getComputedStyle(probe).color
      probe.remove()
      if (!context) return []
      context.fillStyle = color
      context.fillRect(0, 0, 1, 1)
      return [...context.getImageData(0, 0, 1, 1).data.slice(0, 3)]
    }
    const header = element.parentElement?.querySelector('header')
    if (!header) throw new Error('a card without a header')
    const box = header.getBoundingClientRect()
    return {
      edge: resolve(getComputedStyle(element).getPropertyValue('--pk-region-edge-color')),
      divider: resolve(getComputedStyle(header).borderBottomColor),
      // The middle of the header's line: its bottom border.
      y: box.bottom - Number.parseFloat(getComputedStyle(header).borderBottomWidth) / 2,
      x: box.left + box.width / 2,
    }
  })
  const frame = await renderer.iframe.boundingBox()
  if (!frame) throw new Error('the stage has no box')
  const picture = await page.screenshot({clip: {x: frame.x + x - 2, y: frame.y + y - 0.5, width: 4, height: 1}})
  const painted = await page.evaluate(
    async url => {
      const image = new Image()
      image.src = url
      await image.decode()
      const canvas = document.createElement('canvas')
      canvas.width = image.naturalWidth
      canvas.height = image.naturalHeight
      const context = canvas.getContext('2d')
      if (!context) return []
      context.drawImage(image, 0, 0)
      return [...context.getImageData(1, 0, 1, 1).data.slice(0, 3)]
    },
    `data:image/png;base64,${picture.toString('base64')}`,
  )
  const distance = (a: number[], b: number[]) => Math.max(...a.map((value, index) => Math.abs(value - (b[index] ?? 0))))
  const said = (color: number[]) => color.join(', ')
  expect(
    distance(painted, edge),
    `the header's line is the change's edge (${said(edge)}), not the divider (${said(divider)}): ${said(painted)}`,
  ).toBeLessThan(distance(painted, divider))
})
