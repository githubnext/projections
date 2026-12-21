import {test as base, expect, type Locator, type Page} from '@playwright/test'
import {copyFile, mkdtemp, mkdir, readFile, rm, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join, resolve} from 'node:path'
import {startHarness, type Harness} from './harness.js'
import {showAs} from './toolbar.js'
import {spawn as spawnHog, type ChildProcess} from 'node:child_process'

interface Fixtures {
  url: string
  directory: string
  scenarios: string
  bundle: string
}

const graph = resolve('../../renderers/graph/fixtures')
const comparator = resolve('../../../examples/comparators/priority-order/priority-order.comparator.yaml')
const minimal = resolve('../../../examples/renderers/minimal/dist')

/** A scenarios file over the graph fixtures: the default comparator, a custom comparator and a deliberately broken renderer. */
function document(title = 'Service platform') {
  const pair = {before: 'before.json', after: 'after.json'}
  return JSON.stringify(
    {
      format: 'projections.scenarios',
      version: 0,
      title: 'Fixture tests',
      scenarios: [
        {id: 'platform', title, renderer: 'graph', ...pair},
        {
          id: 'priority',
          title: 'Payments first',
          description: 'The priority-order comparator moves the payments step to the front.',
          renderer: 'graph',
          ...pair,
          comparator: {file: 'priority-order.comparator.yaml', options: {priority: ['payments']}},
        },
        {id: 'broken', title: 'Broken renderer', renderer: {bundle: 'broken'}, ...pair},
      ],
    },
    null,
    2,
  )
}

const test = base.extend<{fixtures: Fixtures}>({
  fixtures: async ({browserName, context}, use) => {
    const directory = await mkdtemp(join(tmpdir(), `projections-fixtures-${browserName}-`))
    let server: Harness | undefined
    try {
      await copyFile(join(graph, 'service-platform-before.json'), join(directory, 'before.json'))
      await copyFile(join(graph, 'service-platform-after.json'), join(directory, 'after.json'))
      await copyFile(comparator, join(directory, 'priority-order.comparator.yaml'))
      // The template renderer, broken on purpose: it overflows a phone and draws two legends.
      const bundle = join(directory, 'broken')
      await mkdir(bundle)
      await copyFile(join(minimal, 'renderer.json'), join(bundle, 'renderer.json'))
      const html = await readFile(join(minimal, 'index.html'), 'utf8')
      await writeFile(
        join(bundle, 'index.html'),
        html.replace(
          '</body>',
          '<style>body{min-width:900px}</style><div data-projections-legend>Legend</div><div data-projections-legend>Legend</div></body>',
        ),
      )
      const scenarios = join(directory, 'cases.scenarios.json')
      await writeFile(scenarios, document())
      // The scenarios name the bundle themselves, which is repository code: --trust serves it.
      server = await startHarness(context, ['--fixtures', scenarios, '--trust'])
      await use({url: server.url, directory, scenarios, bundle})
    } finally {
      await server?.close()
      await rm(directory, {recursive: true, force: true})
    }
  },
})

/** At phone widths the sidebar floats over the view and starts closed. */
async function sidebar(page: Page, open = true) {
  if ((page.viewportSize()?.width ?? 1440) >= 768) return
  const toggle = page.getByRole('button', {name: /^(Show|Hide) .* sidebar$/u})
  if (((await toggle.getAttribute('aria-pressed')) === 'true') !== open) await toggle.click()
}

function at(fixtures: Fixtures, scenario: string): string {
  const [origin, fragment] = fixtures.url.split('#')
  return `${origin}?scenario=${encodeURIComponent(scenario)}#${fragment}`
}

async function checks(page: Page) {
  await page
    .getByRole('button', {name: /Run checks/u})
    .first()
    .click()
  const list = page.getByRole('list', {name: 'Built-in checks'})
  // On a phone the panel opens after the click: an absent list has no pending checks either.
  await expect(list).toBeVisible()
  // However long the checks take, within the test's budget.
  await expect(list.locator('[data-status="pending"]')).toHaveCount(0, {timeout: 0})
  return list
}

const probeScript = () => {
  const w = window as unknown as {__probe: unknown[]}
  const log: unknown[] = (w.__probe = [])
  const now = () => Math.round(performance.timeOrigin + performance.now())
  const where = location.pathname.includes('/renderers/') ? 'R' : 'H'
  const push = (...entry: unknown[]) => log.push([now(), where, ...entry])
  addEventListener(
    'message',
    e => {
      const d = e.data as {type?: string; progress?: number; generation?: number} | null
      if (d && typeof d === 'object' && 'type' in d && d.type !== 'hover') push('msg', d.type, d.generation ?? '', d.progress ?? '')
    },
    true,
  )
  let frames = 0
  const raf = () => {
    frames++
    requestAnimationFrame(raf)
  }
  requestAnimationFrame(raf)
  setInterval(() => {
    push('tick', frames)
    frames = 0
  }, 1000)
  if (where === 'H') {
    new MutationObserver(() => {
      const s = globalThis.document.querySelector('.ph')?.getAttribute('data-renderer-status')
      const r = globalThis.document.querySelector('iframe.ph-frame')?.getAttribute('data-revealed')
      const key = `${s}/${r}`
      if ((w as unknown as {k?: string}).k !== key) {
        ;(w as unknown as {k?: string}).k = key
        push('status', key)
      }
    }).observe(globalThis.document, {subtree: true, attributes: true, attributeFilter: ['data-renderer-status', 'data-revealed']})
  }
}

function hogs(count: number): ChildProcess[] {
  return Array.from({length: count}, () => spawnHog(process.execPath, ['-e', 'for(;;){}'], {stdio: 'ignore'}))
}

for (let i = 0; i < 64; i++) {
  test(`instrumented main order ${i}`, async ({page, fixtures, browserName}, info) => {
    test.skip(browserName !== 'webkit' || !info.project.name.includes('mobile'))
    test.setTimeout(240_000)
    const running = hogs(3)
    try {
      await page.addInitScript(probeScript)
      const start = Date.now()
      await page.goto(at(fixtures, 'cases/platform'))
      await expect(page.locator('[data-fixtures-workbench]')).toHaveAttribute('data-mode', 'fixtures')
      await sidebar(page)
      const list = page.getByRole('navigation', {name: 'Scenarios'})
      await expect(list.getByRole('region', {name: 'Fixture tests'}).getByRole('button')).toHaveCount(3)
      const opened = Date.now()
      await expect(page.locator('.ph[data-mode="comparison"][data-renderer-status="ready"]')).toBeVisible({timeout: 40_000})
      const done = Date.now()
      const logs: unknown[] = []
      for (const frame of page.frames()) {
        logs.push(...((await frame.evaluate(() => (window as unknown as {__probe: unknown[]}).__probe).catch(() => [])) ?? []))
        const kit = ((await frame.evaluate(() => (globalThis as {__kitlog?: unknown[]}).__kitlog ?? []).catch(() => [])) ??
          []) as unknown[][]
        logs.push(...kit.map(([t, ...rest]) => [t, 'K', ...rest]))
      }
      const entries = (logs as [number, ...unknown[]][]).sort((a, b) => a[0] - b[0])
      const acked = entries.some(e => e[1] === 'H' && e[2] === 'msg' && e[3] === 'rendered')
      const drawn = entries.find(e => e[1] === 'H' && e[2] === 'msg' && e[3] === 'drawn')?.[0]
      const revealed = entries.find(e => e[1] === 'H' && e[2] === 'status' && String(e[3]).endsWith('/true'))?.[0]
      const anomalous =
        process.env.PROBE_ALL === '1' ||
        !acked ||
        done - opened > 8000 ||
        (drawn !== undefined && revealed !== undefined && revealed - drawn > 3000)
      console.log(
        `SUMMARY ${i} window=${done - opened} total=${done - start} acked=${acked} drawnToReveal=${drawn && revealed ? revealed - drawn : 'n/a'} anomalous=${anomalous}`,
      )
      if (anomalous)
        console.log(`DETAIL ${i}\n` + entries.map(e => [e[0] - start, ...e.slice(1)].join(' ')).join('\n') + `\nENDDETAIL ${i}`)
    } finally {
      for (const hog of running) hog.kill()
    }
  })
}
