// The visual baseline of the built-in renderers: every scenario drawn as PNGs in each comparison mode, at a desktop and
// a phone width, in light and dark (`capture`), and a byte comparison of two such sets (`compare`). `tools visual-diff`
// captures a base revision's renderers and this checkout's with this checkout's CLI and Inspector, then compares them, so
// a change meant to draw nothing differently can show that it doesn't.
//
// node scripts/visual.mjs capture --out DIR [--renderers DIR] [--filter TEXT] [--keys KEY,KEY] [--widths 1280,390] [--themes light,dark]
//   [--workers 2] [--stress]
// node scripts/visual.mjs compare BASE HEAD --out DIR
import {cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {dirname, join, relative, resolve, sep} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parseArgs} from 'node:util'
import {chromium} from '@playwright/test'
import {densityArgs} from '@githubnext/projections-renderer-testing/density'
import {openStage, scenarioKeys, startInspector} from '@githubnext/projections-renderer-testing/playwright'
import {cli, inspectorArguments, stressScenarios} from './inspector.mjs'
import {visualFrames, visualThemes, visualWidths} from './visual-frames.mjs'
import {onlyNestedCornerNoise} from './nested-corners.mjs'

/** Viewport height around the frame, CSS px; the frame itself takes the height its renderer asks for. */
const viewportHeight = 900
/** Room beside the frame, so a frame as wide as the page never brings a scroll bar. */
const viewportSlack = 40
/** Screenshots taken until two in a row are the same byte for byte. */
const stableAttempts = 5
/**
 * Chromium's switches for pictures that come out the same byte for byte, as the CLI's `--png` draws them
 * (`packages/cli/src/browser`): software raster drawn whole, grayscale text without hinting, and sRGB, at the density
 * its pages emulate (1), so renderer frames lay themselves out at their size (`densityArgs` in the testing package).
 */
const deterministic = densityArgs(
  ['--disable-gpu', '--disable-partial-raster', '--disable-lcd-text', '--font-render-hinting=none', '--force-color-profile=srgb'],
  1,
)
/**
 * The most a channel may differ, in levels of 255, and still count as the same picture: Chromium's software raster
 * varies a level or two from run to run where it composites nested frames (the gallery's examples), even with the
 * `deterministic` switches. A change to anything drawn moves far more. Their rounded corners can vary a little more,
 * which `onlyNestedCornerNoise` (`nested-corners.mjs`) excuses there alone.
 */
const noiseLevels = 2
/** The most changed pixels a frame's comparison lists one by one, for `onlyNestedCornerNoise` to read: more is a change. */
const listedChanges = 256
/** How a diff image draws a changed pixel (magenta), and the opacity of the unchanged ones it dims (RGBA). */
const diffPaint = {changed: [255, 0, 255, 255], unchangedAlpha: 64}

const harness = fileURLToPath(new URL('..', import.meta.url))
/** This checkout's Inspector client, as built: its host page, stage and engine draw both revisions. */
const inspectorClient = resolve(harness, '../../host/inspector/dist/client')

const message = error => (error instanceof Error ? error.message.split('\n')[0] : String(error))

/** A bundle's manifest, or an error naming what is wrong with it: a broken bundle is never drawn by a stand-in. */
function bundleManifest(bundle) {
  if (!existsSync(join(bundle, 'index.html'))) throw new Error(`${bundle} has no index.html; build it again`)
  const manifest = JSON.parse(readFileSync(join(bundle, 'renderer.json'), 'utf8'))
  if (typeof manifest?.name !== 'string') throw new TypeError(`${bundle}/renderer.json names no renderer`)
  return manifest
}

/**
 * Inspector assets for `directory`: this checkout's client with `bundles` as its built-in renderers, so a renderer
 * that nests another's document (the gallery's examples) draws the revision's own, while the host stays this checkout's.
 * Ordered as this client orders its own, which resolves a name more than one handles.
 */
function inspectorAssets(bundles, directory) {
  if (!existsSync(join(inspectorClient, 'mount.js'))) {
    throw new Error(`Build the Inspector first (npm run tools -- build packages/host/inspector): ${inspectorClient}`)
  }
  const served = join(inspectorClient, 'renderers')
  cpSync(inspectorClient, directory, {recursive: true, filter: source => source !== served && !source.startsWith(`${served}${sep}`)})
  const order = JSON.parse(readFileSync(join(served, 'index.json'), 'utf8')).renderers.map(entry => entry.name)
  const rank = name => (order.includes(name) ? order.indexOf(name) : order.length)
  const manifests = bundles
    .map(bundle => ({bundle, manifest: bundleManifest(bundle)}))
    .toSorted((a, b) => rank(a.manifest.name) - rank(b.manifest.name))
  for (const {bundle, manifest} of manifests) cpSync(bundle, join(directory, 'renderers', manifest.name), {recursive: true})
  const index = {format: 'projections.renderers', version: 0, renderers: manifests.map(({manifest}) => manifest)}
  writeFileSync(join(directory, 'renderers', 'index.json'), `${JSON.stringify(index, null, 2)}\n`)
}

/** Every scenario key served from `root` (a `packages/renderers` directory), but `stress` ones unless asked. */
function scenariosIn(root, {filter, only, includeStress}) {
  return inspectorArguments(root)
    .fixtures.flatMap(path => scenarioKeys(path))
    .filter(key => includeStress || !stressScenarios.has(key) || only?.includes(key))
    .filter(key => !filter || key.includes(filter))
    .filter(key => !only || only.includes(key))
}

/** Takes screenshots of `target` until two in a row match, so nothing is mid-paint. */
async function stableShot(target) {
  let previous
  for (let attempt = 0; attempt < stableAttempts; attempt++) {
    const shot = await target.screenshot({animations: 'disabled', caret: 'hide'})
    if (previous?.equals(shot)) return {shot, stable: true}
    previous = shot
  }
  return {shot: previous, stable: false}
}

/**
 * A page to draw in, started over when its renderer process dies: a scenario that crashes it fails its frames rather
 * than the run, and the next frame draws in a new page.
 */
function pageSession(context) {
  let page
  return {
    async page() {
      if (!page || page.isClosed()) page = await context.newPage()
      return page
    },
    // A crashed page is left to its context, which closes it with the others when the run ends.
    renew() {
      page = undefined
    },
  }
}

/** Runs `draw` in the session's page; when the page's renderer process dies doing it, once more in a new page. */
async function inPage(session, draw) {
  try {
    return await draw(await session.page())
  } catch (error) {
    if (!/Target crashed|Target closed|has been closed/u.test(message(error))) throw error
    session.renew()
    return draw(await session.page())
  }
}

/**
 * The rounded nested renderer frames a stage's frame draws (the gallery's examples), in its screenshot's pixels: for each
 * nested `iframe`, the box of the nearest of it and its ancestors that rounds its corners, and that radius. What
 * `onlyNestedCornerNoise` reads when the two sides differ.
 */
async function roundedNestedFrames(stage) {
  const frame = await (await stage.iframe.elementHandle())?.contentFrame()
  if (!frame) return []
  return frame.evaluate(() =>
    [...document.querySelectorAll('iframe')].flatMap(nested => {
      for (let element = nested; element && element !== document.body; element = element.parentElement) {
        const radius = Number.parseFloat(getComputedStyle(element).borderTopLeftRadius)
        if (radius > 0) {
          const {x, y, width, height} = element.getBoundingClientRect()
          return [{x, y, width, height, radius}]
        }
      }
      return []
    }),
  )
}

async function captureScenario(session, inspector, key, {widths, themes, out}) {
  const written = []
  const problems = []
  const nested = {}
  for (const width of widths) {
    for (const theme of themes) {
      const common = {scenario: key, width, colorMode: theme}
      let opened
      try {
        opened = await inPage(session, async page => {
          await page.setViewportSize({width: width + viewportSlack, height: viewportHeight})
          const first = await openStage(page, inspector, {...common, progress: 1})
          return {subject: first.subject.mode, state: await first.state()}
        })
      } catch (error) {
        problems.push(`${key} at ${width}-${theme}: ${message(error)}`)
        continue
      }
      const declared = opened.state.capabilities?.comparisonModes
      const modes = declared && declared.length > 0 ? declared : ['animated', 'side-by-side', 'swipe']
      for (const frame of visualFrames(opened.subject, modes)) {
        // Slash-separated on every platform, as manifests and problems name frames; joined natively only to write it.
        const file = `${key}/${width}-${theme}-${frame.name}.png`
        try {
          const {shot, stable, corners} = await inPage(session, async page => {
            await page.setViewportSize({width: width + viewportSlack, height: viewportHeight})
            const stage = await openStage(page, inspector, {...common, ...frame.load})
            if (frame.seek !== undefined) await stage.seek(frame.seek)
            await stage.measure('settle')
            return {...(await stableShot(stage.iframe)), corners: await roundedNestedFrames(stage)}
          })
          if (corners.length) nested[file] = corners
          if (!stable) problems.push(`${file}: still changing after ${stableAttempts} screenshots`)
          mkdirSync(dirname(join(out, file)), {recursive: true})
          writeFileSync(join(out, file), shot)
          written.push(file)
        } catch (error) {
          problems.push(`${file}: ${message(error)}`)
        }
      }
    }
  }
  return {written, problems, nested}
}

/**
 * Draws every scenario served from `renderers` (a `packages/renderers` directory, this one by default) into `out`, one
 * PNG per scenario, width, theme and frame (`<renderer>/<scenario>/<width>-<theme>-<frame>.png`), with
 * `manifest.json` listing what it drew and what failed. The renderers must be built: their bundles are what is drawn.
 */
export async function capture({
  out,
  renderers,
  filter,
  only,
  widths = visualWidths,
  themes = visualThemes,
  workers = 2,
  includeStress = false,
}) {
  if (!existsSync(cli)) throw new Error(`Build the native CLI first (npm run tools -- build packages/cli): ${cli}`)
  const root = renderers ?? resolve(harness, '..')
  const {fixtures, bundles, unbuilt} = inspectorArguments(root)
  if (unbuilt.length) throw new Error(`Build these renderers first, or the Inspector draws its own copies: ${unbuilt.join(', ')}`)
  const keys = scenariosIn(root, {filter, only, includeStress})
  rmSync(out, {recursive: true, force: true})
  mkdirSync(out, {recursive: true})
  const assets = mkdtempSync(join(tmpdir(), 'projections-visual-'))
  try {
    inspectorAssets(bundles, assets)
    return await drawAll({keys, out, widths, themes, workers, root, fixtures, bundles, assets})
  } finally {
    rmSync(assets, {recursive: true, force: true})
  }
}

/** Draws `keys` with an Inspector serving `assets`, and writes the manifest. */
async function drawAll({keys, out, widths, themes, workers, root, fixtures, bundles, assets}) {
  const inspector = await startInspector({cli, fixtures, renderers: bundles, env: {...process.env, PROJECTIONS_INSPECTOR_ASSETS: assets}})
  const browser = await chromium.launch({args: deterministic})
  const version = browser.version()
  const frames = []
  const problems = []
  const nestedByFrame = {}
  try {
    const queue = [...keys]
    const worker = async () => {
      const context = await browser.newContext({deviceScaleFactor: 1, reducedMotion: 'no-preference'})
      const session = pageSession(context)
      try {
        for (let key = queue.shift(); key !== undefined; key = queue.shift()) {
          const result = await captureScenario(session, inspector, key, {widths, themes, out})
          frames.push(...result.written)
          problems.push(...result.problems)
          Object.assign(nestedByFrame, result.nested)
          process.stderr.write(
            `${key}: ${result.written.length} frames${result.problems.length ? `, ${result.problems.length} problems` : ''}\n`,
          )
        }
      } finally {
        await context.close()
      }
    }
    await Promise.all(Array.from({length: Math.max(1, Math.min(workers, keys.length))}, worker))
  } finally {
    await browser.close()
    await inspector.close()
  }
  const manifest = {
    renderers: root,
    browser: `chromium ${version}`,
    widths,
    themes,
    scenarios: keys.length,
    frames: frames.toSorted(),
    problems: problems.toSorted(),
    nestedFrames: Object.fromEntries(Object.entries(nestedByFrame).toSorted(([a], [b]) => (a < b ? -1 : 1))),
  }
  writeFileSync(join(out, 'manifest.json'), `${JSON.stringify(manifest, null, 2)}\n`)
  return manifest
}

function pngs(directory) {
  if (!existsSync(directory)) return []
  return readdirSync(directory, {recursive: true, encoding: 'utf8'})
    .filter(path => path.endsWith('.png'))
    .map(path => path.replaceAll('\\', '/'))
    .toSorted()
}

/**
 * Compares two captures byte for byte. A frame whose bytes differ but no channel by more than `noiseLevels` is listed as
 * `noisy` and counts as unchanged, as is one whose only changes are a nested frame's corner noise (`onlyNestedCornerNoise`,
 * read from both manifests' `nestedFrames`). Each other frame that differs gets a diff image in `out` (the head frame, dimmed, with
 * its changed pixels in magenta) and says how many pixels changed, and both sizes when they differ. Frames only one
 * side drew are listed too.
 */
export async function compare({base, head, out}) {
  const before = new Set(pngs(base))
  const after = new Set(pngs(head))
  const changed = []
  const noisy = []
  const removed = [...before].filter(path => !after.has(path))
  const added = [...after].filter(path => !before.has(path))
  const both = [...after].filter(path => before.has(path))
  const differing = both.filter(path => !readFileSync(join(base, path)).equals(readFileSync(join(head, path))))
  rmSync(out, {recursive: true, force: true})
  const manifestOf = directory => {
    const path = join(directory, 'manifest.json')
    return existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')) : undefined
  }
  const nestedBefore = manifestOf(base)?.nestedFrames ?? {}
  const nestedAfter = manifestOf(head)?.nestedFrames ?? {}
  if (differing.length) {
    mkdirSync(out, {recursive: true})
    const browser = await chromium.launch()
    try {
      const page = await browser.newPage()
      for (const path of differing) {
        const result = await page.evaluate(diffImage, {
          basePng: readFileSync(join(base, path)).toString('base64'),
          headPng: readFileSync(join(head, path)).toString('base64'),
          paint: diffPaint,
          noise: noiseLevels,
          listed: listedChanges,
        })
        const cornerNoise = !result.size && onlyNestedCornerNoise(result, nestedBefore[path] ?? [], nestedAfter[path] ?? [])
        if ((result.pixels === 0 && !result.size) || cornerNoise) {
          noisy.push(path)
          continue
        }
        const file = join(out, path)
        mkdirSync(dirname(file), {recursive: true})
        writeFileSync(file, Buffer.from(result.image, 'base64'))
        changed.push({path, pixels: result.pixels, ...(result.size ? {size: result.size} : {})})
      }
    } finally {
      await browser.close()
    }
  }
  const problems = (side, directory) =>
    manifestOf(directory)?.problems.map(problem => `${side}: ${problem}`) ?? [`${side}: no manifest.json`]
  const perScenario = {}
  for (const path of both) {
    const key = path.split('/').slice(0, 2).join('/')
    perScenario[key] = (perScenario[key] ?? 0) + 1
  }
  return {
    frames: both.length,
    perScenario,
    unchanged: both.length - differing.length + noisy.length,
    changed,
    noisy,
    added,
    removed,
    problems: [...problems('base', base), ...problems('head', head)],
    diffs: changed.length ? out : undefined,
  }
}

/**
 * In the page: how many pixels of two PNGs (base64) differ by more than `noise` levels in a channel, the first `listed` of
 * them (`[x, y, levels]`, `complete` when that is all of them), and a diff image of them: the head frame dimmed, with the
 * changed pixels in `paint.changed`. Frames of different sizes are compared on the larger of each side, where what only
 * one covers counts as changed, and say both sizes.
 */
async function diffImage({basePng, headPng, paint, noise, listed}) {
  const decode = async data => {
    const image = new Image()
    image.src = `data:image/png;base64,${data}`
    await image.decode()
    return image
  }
  const [before, after] = await Promise.all([decode(basePng), decode(headPng)])
  const width = Math.max(before.width, after.width)
  const height = Math.max(before.height, after.height)
  const pixelsOf = image => {
    const canvas = document.createElement('canvas')
    canvas.width = width
    canvas.height = height
    const context = canvas.getContext('2d')
    context.drawImage(image, 0, 0)
    return {canvas, context, data: context.getImageData(0, 0, width, height).data}
  }
  const [base, head] = [pixelsOf(before), pixelsOf(after)]
  const out = head.context.createImageData(width, height)
  const rgba = paint.changed.length
  let pixels = 0
  const changes = []
  for (let index = 0; index < out.data.length; index += rgba) {
    const pixel = head.data.subarray(index, index + rgba)
    const levels = Math.max(...base.data.subarray(index, index + rgba).map((value, channel) => Math.abs(value - pixel[channel])))
    if (levels > noise) {
      pixels++
      const at = index / rgba
      if (changes.length < listed) changes.push([at % width, Math.floor(at / width), levels])
      out.data.set(paint.changed, index)
    } else {
      const grey = (pixel[0] + pixel[1] + pixel[2]) / 3
      out.data.set([grey, grey, grey, paint.unchangedAlpha], index)
    }
  }
  head.context.putImageData(out, 0, 0)
  const sized = before.width !== after.width || before.height !== after.height
  return {
    pixels,
    changes,
    complete: changes.length === pixels,
    image: head.canvas.toDataURL('image/png').split(',')[1],
    ...(sized ? {size: `${before.width}×${before.height} → ${after.width}×${after.height}`} : {}),
  }
}

const list = value =>
  value
    ?.split(',')
    .map(item => item.trim())
    .filter(Boolean)

if (import.meta.main) {
  const {positionals, values} = parseArgs({
    allowPositionals: true,
    options: {
      out: {type: 'string'},
      renderers: {type: 'string'},
      filter: {type: 'string'},
      keys: {type: 'string'},
      widths: {type: 'string'},
      themes: {type: 'string'},
      workers: {type: 'string'},
      stress: {type: 'boolean', default: false},
    },
  })
  const [command, ...rest] = positionals
  if (command === 'capture' && values.out) {
    const manifest = await capture({
      out: resolve(values.out),
      ...(values.renderers ? {renderers: resolve(values.renderers)} : {}),
      ...(values.filter ? {filter: values.filter} : {}),
      ...(values.keys ? {only: list(values.keys)} : {}),
      ...(values.widths ? {widths: list(values.widths).map(Number)} : {}),
      ...(values.themes ? {themes: list(values.themes)} : {}),
      ...(values.workers ? {workers: Number(values.workers)} : {}),
      includeStress: values.stress,
    })
    console.log(JSON.stringify({scenarios: manifest.scenarios, frames: manifest.frames.length, problems: manifest.problems}))
  } else if (command === 'compare' && rest.length === 2 && values.out) {
    const report = await compare({base: resolve(rest[0]), head: resolve(rest[1]), out: resolve(values.out)})
    console.log(JSON.stringify({...report, diffs: report.diffs ? relative(process.cwd(), report.diffs) : undefined}))
  } else {
    console.error(
      'Usage: visual.mjs capture --out DIR [--renderers DIR] [--filter TEXT] [--keys KEY,KEY] [--widths 1280,390] [--themes light,dark] [--workers 2] [--stress]',
    )
    console.error('       visual.mjs compare BASE HEAD --out DIR')
    process.exitCode = 2
  }
}
