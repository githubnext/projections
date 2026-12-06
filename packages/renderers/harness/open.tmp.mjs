import {chromium} from '@playwright/test'
import {openStage, startInspector} from '@githubnext/projections-renderer-testing/playwright'
import {cli, inspectorArguments} from './scripts/inspector.mjs'
const {fixtures, bundles} = inspectorArguments()
const inspector = await startInspector({cli, fixtures, renderers: bundles})
const browser = await chromium.launch()
const page = await browser.newPage({viewport: {width: 1200, height: 900}})
page.on('console', m => {
  if (m.text().includes('DEBUG')) console.log(m.text().slice(0, 600))
})
const [key, mode, progress, width] = process.argv.slice(2)
const stage = await openStage(page, inspector, {
  scenario: key,
  progress: Number(progress),
  comparisonMode: mode,
  width: Number(width),
  height: 700,
})
await stage.measure('settle')
const m = await stage.measure('opening', [])
console.log(
  JSON.stringify(
    m.canvases.map(c => ({zoom: c.zoom, start: c.start, area: c.area, smallest: c.smallestText})),
    null,
    1,
  ),
)
console.log(
  await stage.frame.locator('body').evaluate(b => {
    const s = b.querySelector('.graph-scroll')
    const nodes = [...b.querySelectorAll('.graph-node[data-entity-id]')]
      .map(n => {
        const r = n.getBoundingClientRect()
        return {
          id: n.getAttribute('data-entity-id'),
          top: Math.round(r.top),
          left: Math.round(r.left),
          op: getComputedStyle(n).opacity,
          attr: n.getAttribute('opacity'),
        }
      })
      .sort((a, b) => a.top - b.top)
    return JSON.stringify({scrollTop: s.scrollTop, scrollLeft: s.scrollLeft, first: nodes.slice(0, 6), count: nodes.length})
  }),
)
console.log(
  await stage.frame.locator('body').evaluate(b =>
    JSON.stringify(
      [...b.querySelectorAll('[data-change]')]
        .filter(e => e.matches('.graph-node'))
        .slice(0, 8)
        .map(e => {
          const r = e.getBoundingClientRect()
          return [
            e.getAttribute('data-entity-id'),
            e.getAttribute('data-change'),
            Math.round(r.left),
            Math.round(r.top),
            Math.round(r.width),
            Math.round(r.height),
          ]
        }),
    ),
  ),
)
await stage.iframe.screenshot({path: process.argv[6] ?? '/tmp/open.png'})
await browser.close()
await inspector.close()
