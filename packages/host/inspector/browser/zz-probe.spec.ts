import {test as base, expect, type Locator, type Page} from '@playwright/test'
import {copyFile, mkdtemp, mkdir, readFile, rm, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join, resolve} from 'node:path'
import {startHarness, type Harness} from './harness.js'
import {showAs} from './toolbar.js'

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
      const d = e.data as {type?: string; progress?: number} | null
      if (d && typeof d === 'object' && 'type' in d) push('msg', d.type, d.progress ?? '')
    },
    true,
  )
  let frames = 0
  const raf = () => {
    frames++
    requestAnimationFrame(raf)
  }
  requestAnimationFrame(raf)
  let ros = 0
  const RO = window.ResizeObserver
  window.ResizeObserver = class extends RO {
    constructor(cb: ResizeObserverCallback) {
      super((e, o) => {
        ros++
        cb(e, o)
      })
    }
  }
  let last = now()
  setInterval(() => {
    const t = now()
    let extra = ''
    if (where === 'H') {
      const f = globalThis.document.querySelector<HTMLIFrameElement>('iframe.ph-frame')
      if (f) {
        const r = f.getBoundingClientRect()
        extra = `frame=${Math.round(r.x)},${Math.round(r.y)},${Math.round(r.width)}x${Math.round(r.height)} op=${getComputedStyle(f).opacity} vis=${getComputedStyle(f).visibility}`
      }
    }
    push('tick', t - last, `raf=${frames}`, `ro=${ros}`, globalThis.document.visibilityState, extra)
    last = t
    frames = 0
    ros = 0
  }, 250)
  if (where === 'R') {
    const W = window.Worker
    window.Worker = class extends W {
      constructor(url: string | URL, o?: WorkerOptions) {
        super(url, o)
        push('worker-new')
        this.addEventListener('message', () => push('worker-reply'))
        this.addEventListener('error', () => push('worker-error'))
      }
      override postMessage(m: unknown, t?: unknown) {
        push('worker-post', (m as {cmd?: string})?.cmd ?? '')
        super.postMessage(m, t as Transferable[])
      }
    }
    const op = window.parent.postMessage.bind(window.parent)
    window.parent.postMessage = ((m: {type?: string}, o: string) => {
      push('post', m?.type)
      op(m, o)
    }) as typeof window.postMessage
  }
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

async function probe(page: Page, fixtures: Fixtures, label: string, readyFirst: boolean) {
  await page.addInitScript(probeScript)
  const start = Date.now()
  await page.goto(at(fixtures, 'cases/platform'))
  await expect(page.locator('[data-fixtures-workbench]')).toHaveAttribute('data-mode', 'fixtures')
  if (!readyFirst) await sidebar(page)
  const clicked = Date.now()
  await expect(page.locator('.ph[data-mode="comparison"][data-renderer-status="ready"]')).toBeVisible({timeout: 60_000})
  const done = Date.now()
  if (readyFirst) await sidebar(page)
  const logs: unknown[] = []
  for (const frame of page.frames())
    logs.push(...((await frame.evaluate(() => (window as unknown as {__probe: unknown[]}).__probe).catch(() => [])) ?? []))
  const entries = logs as [number, string, string, ...unknown[]][]
  const rafs = entries
    .filter(l => l[1] === 'H' && l[2] === 'tick' && l[0] >= clicked && l[0] <= done)
    .map(l => Number(String(l[4]).slice(4)))
  const windows = rafs.length
  const total = rafs.reduce((a, b) => a + b, 0)
  const rel = entries
    .sort((a, b) => a[0] - b[0])
    .filter(l => l[2] !== 'tick')
    .map(l => [l[0] - start, ...l.slice(1)].join(' '))
  console.log(
    `PROBE ${label} total=${done - start} wait=${done - clicked} hostRafPerWindow=${(total / Math.max(1, windows)).toFixed(2)}\n` +
      rel.join('\n') +
      `\nENDPROBE`,
  )
}

import {spawn as spawnHog, type ChildProcess} from 'node:child_process'
function hogs(count: number): ChildProcess[] {
  return Array.from({length: count}, () => spawnHog(process.execPath, ['-e', 'for(;;){}'], {stdio: 'ignore'}))
}
for (let i = 0; i < 16; i++) {
  for (const [variant, readyFirst] of [
    ['A', false],
    ['B', true],
  ] as const) {
    test(`probe ${variant} loaded ${i}`, async ({page, fixtures, browserName}, info) => {
      test.skip(browserName !== 'webkit' || !info.project.name.includes('mobile'))
      test.setTimeout(240_000)
      const running = hogs(2)
      try {
        await probe(page, fixtures, `${variant}${i}`, readyFirst)
      } finally {
        for (const hog of running) hog.kill()
      }
    })
  }
}
