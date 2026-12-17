import {expect, test, type Page} from '@playwright/test'
import {extraction, openRenderer} from '@githubnext/projections-renderer-harness/playwright'

const service = (id: string) => ({id, kind: 'service', label: id})
const calls = (from: string, to: string) => ({id: `${from}->${to}`, kind: 'calls', from, to})
// Before is two cards in one column; After is taller and wider, so each drawn alone would be framed differently.
const before = extraction('graph/v0', [service('checkout'), service('legacy')], [calls('checkout', 'legacy')])
const after = extraction('graph/v0', ['checkout', 'payments', 'cart', 'queue', 'worker', 'ledger', 'database'].map(service), [
  calls('checkout', 'payments'),
  calls('checkout', 'cart'),
  calls('checkout', 'queue'),
  calls('queue', 'worker'),
  calls('payments', 'ledger'),
  calls('worker', 'database'),
])
/** A pane narrower than After's drawing, so After is fitted smaller than Before would be on its own. */
const frame = {width: 360, height: 640}

/** Where a held pane draws its cards, in its frame: the top of the highest card, and the width of the card both draw. */
async function paneDrawing(page: Page, pane: 'before' | 'after') {
  const renderer = await openRenderer(page, {renderer: 'graph', before, after, pane, progress: pane === 'before' ? 0 : 1, ...frame})
  await renderer.measure('settle')
  const tops = await renderer.frame.locator('.graph-node').evaluateAll(nodes => nodes.map(node => node.getBoundingClientRect().top))
  const shared = await renderer.frame.locator('.graph-node[data-entity-id="checkout"]').first().boundingBox()
  expect(tops.length, `${pane} draws its cards`).toBeGreaterThan(0)
  if (!shared) throw new Error(`${pane} draws no checkout card`)
  return {top: Math.min(...tops), width: shared.width}
}

// Side by side and swipe send each pane the same held-pane environment (`RendererEnvironment.pane`); only the host
// arranges them differently, so one pair of held panes covers both modes.
test('the two held panes of an unequal pair draw at one scale and line up at the top', async ({page}) => {
  const left = await paneDrawing(page, 'before')
  const right = await paneDrawing(page, 'after')
  expect(Math.abs(left.top - right.top), `tops ${left.top} and ${right.top}`).toBeLessThanOrEqual(1)
  expect(Math.abs(left.width - right.width), `checkout ${left.width} and ${right.width} wide`).toBeLessThanOrEqual(0.5)
})
