import {chromium, devices} from '@playwright/test'
import {checkScenario, startInspector} from '@githubnext/projections-renderer-testing/playwright'
import {cli, inspectorArguments} from './scripts/inspector.mjs'
const {fixtures, bundles} = inspectorArguments()
const inspector = await startInspector({cli, fixtures, renderers: bundles})
const browser = await chromium.launch()
const page = await browser.newPage({...devices['Desktop Chrome']})
for (const key of process.argv.slice(3)) {
  const results = await checkScenario(page, inspector, key, {checks: process.argv[2].split(',')})
  for (const r of results.filter(r => r.status === 'fail')) console.log(key, r.id, '\n  ' + r.details.join('\n  '))
}
await browser.close()
await inspector.close()
