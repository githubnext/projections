// Temporary: screenshots of a scenario. Usage: node shot.tmp.mjs <key> <outprefix> [width] [modes...]
import {chromium} from '@playwright/test'
import {connectInspector, openStage} from '@githubnext/projections-renderer-testing/playwright'
const [key, out, width = '1200', ...modes] = process.argv.slice(2)
const browser = await chromium.launch()
const page = await browser.newPage({viewport: {width: Number(width), height: 900}})
const inspector = connectInspector('http://127.0.0.1:4460/')
for (const spec of modes.length ? modes : ['diff']) {
  const [mode, progress = '1'] = spec.split('@')
  const stage = await openStage(page, inspector, {scenario: key, progress: Number(progress), comparisonMode: mode})
  await stage.measure('settle')
  await stage.iframe.screenshot({path: `${out}-${mode}-${progress}.png`})
  console.log(`${out}-${mode}-${progress}.png`)
}
await browser.close()
