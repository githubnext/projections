// `projections compare --html`: one file that presents a comparison with its real renderer and full interaction,
// opened from disk with every network request refused, as someone the file was sent to would open it.
import {test, expect, type Request} from '@playwright/test'
import {execFileSync, spawnSync} from 'node:child_process'
import {mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {gunzipSync} from 'node:zlib'
import {join, resolve} from 'node:path'
import {pathToFileURL} from 'node:url'

const cli = process.env.PROJECTIONS_CLI ?? 'projections'
const fixtures = resolve(import.meta.dirname, '../../renderers/graph/fixtures')
let root: string
let page: string
let artifact: string
let stderr: string

test.beforeAll(() => {
  root = mkdtempSync(join(tmpdir(), 'projections-html-export-'))
  // A repository that defines the projection with a built-in renderer; the comparison is of two saved extractions,
  // so nothing runs.
  const repository = join(root, 'repo')
  mkdirSync(join(repository, '.github/projections/deps'), {recursive: true})
  writeFileSync(
    join(repository, '.github/projections/deps/projection.json'),
    JSON.stringify({id: 'deps', title: 'Dependencies', extractor: {command: ['node', 'extract.mjs']}, renderer: 'dependencies'}),
  )
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=Export', '-c', 'user.email=export@example.invalid', '-c', 'commit.gpgsign=false', ...args], {
      cwd: repository,
      stdio: 'pipe',
    })
  git('init', '-q', '--initial-branch=main')
  git('commit', '-q', '--allow-empty', '-m', 'Start')
  page = join(root, 'change.html')
  artifact = join(root, 'change.artifact.html')
  const compared = spawnSync(
    cli,
    [
      'compare',
      '--before-extraction',
      join(fixtures, 'npm-workspace-v1.json'),
      '--after-extraction',
      join(fixtures, 'npm-workspace-v2.json'),
      '-p',
      'deps',
      '--json',
      '--html',
      page,
      '--pr-artifact',
      artifact,
    ],
    {cwd: repository, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024},
  )
  if (compared.status !== 0) throw new Error(`projections compare --html failed: ${compared.stderr}`)
  stderr = compared.stderr
  // The JSON document still comes on stdout.
  expect(JSON.parse(compared.stdout)).toMatchObject({format: 'projections.comparison'})
})

test.afterAll(() => {
  rmSync(root, {recursive: true, force: true, maxRetries: 10, retryDelay: 200})
})

test('an exported comparison opens from disk with no network, and hovers, selects and plays', async ({context}) => {
  // Says where it wrote the page, and how large it is.
  expect(stderr).toContain(`Wrote ${page} (`)
  const html = readFileSync(page, 'utf8')
  expect(html).toContain('<title>Dependencies · Comparison</title>')
  // It carries the licenses of everything it bundles: Projections' own in the open, the rest gzipped beside it.
  expect(html).toMatch(/^<!doctype html>\n<!--\nMade with Projections [^\n]*\n[\s\S]*MIT License[\s\S]*?-->/u)
  const notices = /<script type="application\/gzip" id="projections-notices">([^<]+)<\/script>/u.exec(html)?.[1]
  expect(gunzipSync(Buffer.from(notices ?? '', 'base64')).toString('utf8')).toContain('===== react ')
  // Every request that isn't the file itself fails, so the page works only if it needs nothing else.
  const fetched: string[] = []
  const record = (request: Request) => {
    if (!/^(?:file|data|blob|about):/u.test(request.url())) fetched.push(request.url())
  }
  context.on('request', record)
  await context.route(/^https?:/u, route => route.abort('blockedbyclient'))
  await context.setOffline(true)
  const tab = await context.newPage()
  const errors: string[] = []
  tab.on('pageerror', error => errors.push(error.message))
  await tab.goto(pathToFileURL(page).href)

  // The real renderer draws the comparison in its sandboxed frame.
  const frames = tab.locator('iframe.ph-frame')
  await expect(frames.first()).toHaveAttribute('sandbox', 'allow-scripts', {timeout: 30_000})
  const frame = frames.first().contentFrame()
  const packages = frame.locator('[data-entity-id^="package:"]')
  await expect(packages.first()).toBeVisible({timeout: 30_000})

  // The scope switch shows everything, then the changes again.
  const scope = tab.getByRole('radiogroup', {name: 'Scope'})
  await scope.getByRole('radio', {name: /^All/u}).click()
  await expect(scope.getByRole('radio', {name: /^All/u})).toBeChecked()

  // Hovering an item rings it, and clicking selects it.
  const item = packages.first()
  await item.hover()
  await expect(item).toHaveAttribute('data-projections-hovered', /.*/u)
  await item.click()
  await expect(item).toHaveAttribute('aria-pressed', 'true')

  // Animated, the transition's slider moves the renderer's frame: Home draws the before revision.
  await tab.getByRole('radiogroup', {name: 'Comparison mode'}).first().getByRole('radio', {name: 'Animated', exact: true}).click()
  await expect(tab.locator('.ph[data-rendered-progress="1"]')).toBeVisible({timeout: 15_000})
  await expect(async () => {
    await tab.getByRole('group', {name: 'Comparison playback'}).getByRole('slider', {name: 'Transition'}).press('Home')
    await expect(tab.locator('.ph[data-progress="0"][data-rendered-progress="0"]')).toBeVisible({timeout: 2000})
  }).toPass()

  expect(fetched).toEqual([])
  expect(errors).toEqual([])
})

test("selecting an item or a relationship in an exported page opens the view's detail card", async ({page: tab}) => {
  await tab.goto(pathToFileURL(page).href)
  const frame = tab.locator('iframe.ph-frame').first().contentFrame()
  const card = tab.locator('[data-detail-card]')
  // The card is the selection's one details surface: nothing else details it beside the view.
  const surfaces = tab.locator('[data-detail-card], [data-detail-panel], aside[aria-label="Details"]')

  // An item: the card is about it, with no docked Details panel to take its place.
  const item = frame.locator('[data-entity-id^="package:"][role="button"]').first()
  await expect(item).toBeVisible({timeout: 30_000})
  const itemId = await item.getAttribute('data-entity-id')
  expect(itemId).toMatch(/^package:/u)
  await item.click()
  await expect(card).toHaveAttribute('data-detail-card', itemId ?? '')
  await expect(card.getByRole('heading', {level: 3})).toBeVisible()
  await expect(surfaces).toHaveCount(1)
  await card.getByRole('button', {name: 'Close details'}).click()
  await expect(card).toHaveCount(0)

  // A relationship, clicked on its line where nothing covers it: the card is about it and lists its endpoints.
  const graph = frame.locator('svg.graph')
  const target = await graph.evaluate((svg: SVGSVGElement) => {
    const bounds = svg.getBoundingClientRect()
    for (const path of svg.querySelectorAll<SVGPathElement>('.edge-hit[role="button"]')) {
      const id = path.closest('.graph-link')?.getAttribute('data-entity-id')
      const matrix = path.getScreenCTM()
      if (!id || !matrix) continue
      const middle = path.getPointAtLength(path.getTotalLength() / 2)
      const at = new DOMPoint(middle.x, middle.y).matrixTransform(matrix)
      if (path.ownerDocument.elementFromPoint(at.x, at.y) !== path) continue
      return {id, x: at.x - bounds.left, y: at.y - bounds.top}
    }
    return undefined
  })
  if (!target) throw new Error('no relationship has its middle uncovered')
  // Pressed where the line is: the graph is what Playwright sees there, and the line inside it takes the click.
  await graph.click({position: {x: target.x, y: target.y}})
  await expect(card).toHaveAttribute('data-detail-card', target.id)
  await expect(card.getByRole('button', {name: /^From: /u})).toBeVisible()
})

/** How long a pull request artifact page's loading indicators wait while it holds a still (INDICATOR_DELAY). */
const indicatorDelayMs = 600

/** GitHub's policy for an `embedded_html` artifact's preview frame, as measured from its response. */
const previewPolicy =
  "object-src 'none'; style-src 'unsafe-inline'; default-src 'none'; base-uri 'none'; child-src 'none'; media-src 'none'; form-action 'none'; frame-src 'none'; img-src data: blob:; manifest-src 'none'; worker-src 'none'; connect-src 'none'; font-src data:; script-src 'unsafe-inline'; sandbox allow-scripts"

test("a pull request artifact page starts its viewer when GitHub's preview inserts it as HTML, where its scripts don't run", async ({
  page: tab,
}) => {
  const html = readFileSync(artifact, 'utf8')
  // As the preview does: the page's HTML set as the body's, once the frame has loaded, then a DOMContentLoaded of its own.
  const preview = `<!doctype html><html><head><meta charset="utf-8"></head><body><script>
    addEventListener('load', () => {
      document.body.innerHTML = ${JSON.stringify(html).replaceAll('<', '\\u003c')}
      document.dispatchEvent(new Event('DOMContentLoaded'))
    })
  </script></body></html>`
  await tab.route('http://preview.test/', route =>
    route.fulfill({contentType: 'text/html; charset=utf-8', headers: {'content-security-policy': previewPolicy}, body: preview}),
  )
  await tab.goto('http://preview.test/')
  const frames = tab.locator('iframe.ph-frame')
  await expect(frames.first()).toHaveAttribute('srcdoc', /.+/u, {timeout: 30_000})
  await expect(frames.first().contentFrame().locator('[data-entity-id^="package:"]').first()).toBeVisible({timeout: 30_000})
})

test("a pull request artifact page's still shows only on the stage's box, where the drawing lands, with no loading screen before it", async ({
  page: tab,
}) => {
  // Each frame while the still shows: its box and the stage's, as the view lays out and the notices above it arrive.
  await tab.addInitScript(delayMs => {
    const seen: string[] = []
    Reflect.set(globalThis, 'stillFrames', seen)
    const box = (element: Element | null) => {
      const rect = element?.getBoundingClientRect()
      return rect ? [rect.left, rect.top, rect.width, rect.height].map(Math.round).join(',') : 'none'
    }
    const sample = () => {
      const layer = document.querySelector('.projections-placeholder')
      if (layer && getComputedStyle(layer).visibility === 'visible') {
        seen.push(`${box(layer)} ${box(document.querySelector('.ph-workspace'))}`)
      }
      // While a still is coming or held, the view's own loading indicators wait (INDICATOR_DELAY) rather than flash before
      // it; one under the placed still, in the stage, isn't seen at all.
      const placed = layer && getComputedStyle(layer).visibility === 'visible' ? layer.getBoundingClientRect() : undefined
      const covered = (element: Element) => {
        const rect = element.getBoundingClientRect()
        return (
          placed !== undefined &&
          rect.left >= placed.left &&
          rect.top >= placed.top &&
          rect.right <= placed.right &&
          rect.bottom <= placed.bottom
        )
      }
      const shown = [...document.querySelectorAll('.ph-loading')].find(
        element => getComputedStyle(element).visibility === 'visible' && !covered(element),
      )
      if (layer && shown && performance.now() < delayMs) seen.push(`loading ${shown.textContent}`)
      if (seen.length < 2000) requestAnimationFrame(sample)
    }
    requestAnimationFrame(sample)
  }, indicatorDelayMs)
  await tab.goto(pathToFileURL(artifact).href)
  await expect(tab.locator('iframe.ph-frame').first()).toHaveAttribute('srcdoc', /.+/u, {timeout: 30_000})
  await expect(tab.locator('.projections-placeholder')).toHaveCount(0, {timeout: 30_000})
  const frames = await tab.evaluate(() => {
    const seen: unknown = Reflect.get(globalThis, 'stillFrames')
    return Array.isArray(seen) ? seen.filter((frame): frame is string => typeof frame === 'string') : []
  })
  expect(frames.length).toBeGreaterThan(0)
  for (const frame of frames) {
    const [still, stage] = frame.split(' ')
    expect(still, 'the still is on the stage').toBe(stage)
  }
})

test("a pull request artifact page presents the comparison from disk in GitHub's policy, its details docked beside the view", async ({
  page: tab,
}) => {
  const errors: string[] = []
  tab.on('pageerror', error => errors.push(error.message))
  await tab.goto(pathToFileURL(artifact).href)
  // Its renderer frame is a srcdoc document, which GitHub's frame-src 'none' allows, and keeps its sandbox.
  const frames = tab.locator('iframe.ph-frame')
  await expect(frames.first()).toHaveAttribute('sandbox', 'allow-scripts', {timeout: 30_000})
  await expect(frames.first()).toHaveAttribute('srcdoc', /.+/u)
  const renderer = frames.first().contentFrame()
  await expect(renderer.locator('[data-entity-id^="package:"]').first()).toBeVisible({timeout: 30_000})
  // The still held over the stage while the view started has faded into the drawing, and the fallback is gone.
  await expect(tab.locator('.projections-placeholder')).toHaveCount(0)
  await expect(tab.locator('.projections-still')).toHaveCount(0)
  await tab.getByRole('radiogroup', {name: 'Scope'}).getByRole('radio', {name: /^All/u}).click()
  const panel = tab.locator('[data-detail-panel]')
  const surfaces = tab.locator('[data-detail-card], [data-detail-panel], aside[aria-label="Details"]')

  // A modified item: one details surface, the docked panel, its header level with the toolbar; only what changed.
  await renderer.locator('[data-entity-id="package:express"][role="button"]').first().click()
  await expect(panel).toHaveAttribute('data-detail-panel', 'package:express')
  await expect(surfaces).toHaveCount(1)
  await expect(panel.locator('[data-change="modified"]').first()).toBeVisible()
  await expect(panel.getByRole('heading', {name: 'Changed'})).toBeVisible()
  await expect(panel.getByRole('heading', {name: 'Properties'})).toHaveCount(0)
  const toolbar = await tab.locator('.ph-toolbar').first().boundingBox()
  const header = await panel.locator('header').boundingBox()
  expect(header && header.y + header.height).toBe(toolbar && toolbar.y + toolbar.height)

  // An unchanged one says so once, then shows its properties.
  await renderer.locator('[data-entity-id="workspace:@shop/web"][role="button"]').first().click()
  await expect(panel).toHaveAttribute('data-detail-panel', 'workspace:@shop/web')
  await expect(panel.getByText('No changes in this comparison.')).toBeVisible()
  await expect(panel.getByRole('heading', {name: 'Properties'})).toBeVisible()
  await expect(surfaces).toHaveCount(1)

  // Closing it clears the selection, and the view takes the room back.
  await panel.getByRole('button', {name: 'Close details'}).click()
  await expect(surfaces).toHaveCount(0)
  expect(errors).toEqual([])
})

test("the notice naming the saved files is a band of the exported page, and About this projection's on a pull request's", async ({
  page: tab,
}) => {
  const saved = /Compared saved extractions: before is npm-workspace-v1\.json/u
  const about = tab.getByRole('dialog', {name: 'About this projection'})
  await tab.goto(pathToFileURL(page).href)
  const band = tab.locator('[data-band="notices"]')
  await expect(band).toContainText(saved, {timeout: 30_000})
  // Dismissed, it moves to About this projection for as long as the page is open.
  await band.getByRole('button', {name: /^Dismiss/u}).click()
  await expect(band).toHaveCount(0)
  await tab.getByRole('button', {name: 'About this projection'}).click()
  await expect(about.getByRole('region', {name: 'Notices'})).toContainText(saved)
  await tab.reload()
  await expect(tab.locator('[data-band="notices"]')).toContainText(saved, {timeout: 30_000})

  // A pull request names its base and head, so its artifact page says which files they were only there.
  await tab.goto(pathToFileURL(artifact).href)
  await expect(tab.locator('iframe.ph-frame').first()).toHaveAttribute('srcdoc', /.+/u, {timeout: 30_000})
  await expect(tab.getByText(saved)).toHaveCount(0)
  await tab.getByRole('button', {name: 'About this projection'}).click()
  await expect(about.getByRole('region', {name: 'Notices'})).toContainText(saved)
})

test('a pull request artifact page whose scripts never run shows its still and its change list, after a moment', async ({browser}) => {
  const context = await browser.newContext({javaScriptEnabled: false})
  const tab = await context.newPage()
  await tab.goto(pathToFileURL(artifact).href)
  const fallback = tab.locator('.projections-still')
  // Not at once: a page whose scripts run never shows it.
  await expect(fallback).toBeHidden()
  await expect(fallback).toBeVisible({timeout: 5000})
  await expect(fallback.locator('img')).toHaveAttribute('width', /^\d+$/u)
  await expect(fallback.locator('pre')).toContainText('change')
  await context.close()
})
