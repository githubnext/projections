// The visual baseline of the built-in renderers: every scenario drawn as PNGs in each comparison mode, at a desktop and
// a phone width, in light and dark (`capture`), and a byte comparison of two such sets (`compare`). `tools visual-diff`
// captures a base revision's renderers and this checkout's with this checkout's CLI and Inspector, then compares them, so
// a change meant to draw nothing differently can show that it doesn't.
//
// node scripts/visual.mjs capture --out DIR [--renderers DIR] [--filter TEXT] [--widths 1280,390] [--themes light,dark]
//   [--workers 4] [--stress]
// node scripts/visual.mjs compare BASE HEAD --out DIR
import {existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs'
import {dirname, join, relative, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parseArgs} from 'node:util'
import {chromium} from '@playwright/test'
import {openStage, scenarioKeys, startInspector} from '@githubnext/projections-renderer-testing/playwright'
import {cli, inspectorArguments, stressScenarios} from './inspector.mjs'
import {visualFrames, visualThemes, visualWidths} from './visual-frames.mjs'

/** Viewport height around the frame, CSS px; the frame itself takes the height its renderer asks for. */
const viewportHeight = 900
/** Room beside the frame, so a frame as wide as the page never brings a scroll bar. */
const viewportSlack = 40
/** Screenshots taken until two in a row are the same byte for byte. */
const stableAttempts = 5
/** How a diff image draws a changed pixel (magenta), and the opacity of the unchanged ones it dims (RGBA). */
const diffPaint = {changed: [255, 0, 255, 255], unchangedAlpha: 64}

const harness = fileURLToPath(new URL('..', import.meta.url))

/** Every scenario key served from `root` (a `packages/renderers` directory), but `stress` ones unless asked. */
function scenariosIn(root, {filter, includeStress}) {
  return inspectorArguments(root)
    .fixtures.flatMap(path => scenarioKeys(path))
    .filter(key => includeStress || !stressScenarios.has(key))
    .filter(key => !filter || key.includes(filter))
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

async function captureScenario(page, inspector, key, {widths, themes, out}) {
  const written = []
  const problems = []
  for (const width of widths) {
    for (const theme of themes) {
      await page.setViewportSize({width: width + viewportSlack, height: viewportHeight})
      const common = {scenario: key, width, colorMode: theme}
      const first = await openStage(page, inspector, {...common, progress: 1})
      const state = await first.state()
      const declared = state.capabilities?.comparisonModes
      const modes = declared && declared.length > 0 ? declared : ['animated', 'side-by-side', 'swipe']
      for (const frame of visualFrames(first.subject.mode, modes)) {
        const file = join(key, `${width}-${theme}-${frame.name}.png`)
        try {
          const stage = await openStage(page, inspector, {...common, ...frame.load})
          if (frame.seek !== undefined) await stage.seek(frame.seek)
          await stage.measure('settle')
          const {shot, stable} = await stableShot(stage.iframe)
          if (!stable) problems.push(`${file}: still changing after ${stableAttempts} screenshots`)
          mkdirSync(dirname(join(out, file)), {recursive: true})
          writeFileSync(join(out, file), shot)
          written.push(file)
        } catch (error) {
          problems.push(`${file}: ${error instanceof Error ? error.message.split('\n')[0] : String(error)}`)
        }
      }
    }
  }
  return {written, problems}
}

/**
 * Draws every scenario served from `renderers` (a `packages/renderers` directory, this one by default) into `out`, one
 * PNG per scenario, width, theme and frame (`<renderer>/<scenario>/<width>-<theme>-<frame>.png`), with
 * `manifest.json` listing what it drew and what failed. The renderers must be built: their bundles are what is drawn.
 */
export async function capture({out, renderers, filter, widths = visualWidths, themes = visualThemes, workers = 4, includeStress = false}) {
  if (!existsSync(cli)) throw new Error(`Build the native CLI first (npm run tools -- build packages/cli): ${cli}`)
  const root = renderers ?? resolve(harness, '..')
  const {fixtures, bundles, unbuilt} = inspectorArguments(root)
  if (unbuilt.length) throw new Error(`Build these renderers first, or the Inspector draws its own copies: ${unbuilt.join(', ')}`)
  const keys = scenariosIn(root, {filter, includeStress})
  rmSync(out, {recursive: true, force: true})
  mkdirSync(out, {recursive: true})
  const inspector = await startInspector({cli, fixtures, renderers: bundles})
  const browser = await chromium.launch()
  const version = browser.version()
  const frames = []
  const problems = []
  try {
    const queue = [...keys]
    const worker = async () => {
      const context = await browser.newContext({deviceScaleFactor: 1, reducedMotion: 'no-preference'})
      const page = await context.newPage()
      try {
        for (let key = queue.shift(); key !== undefined; key = queue.shift()) {
          const result = await captureScenario(page, inspector, key, {widths, themes, out})
          frames.push(...result.written)
          problems.push(...result.problems)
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
 * Compares two captures byte for byte. Each frame that differs gets a diff image in `out` (the head frame, dimmed, with
 * its changed pixels in magenta) and says how many pixels changed, and both sizes when they differ. Frames only one
 * side drew are listed too.
 */
export async function compare({base, head, out}) {
  const before = new Set(pngs(base))
  const after = new Set(pngs(head))
  const changed = []
  const removed = [...before].filter(path => !after.has(path))
  const added = [...after].filter(path => !before.has(path))
  const both = [...after].filter(path => before.has(path))
  const differing = both.filter(path => !readFileSync(join(base, path)).equals(readFileSync(join(head, path))))
  rmSync(out, {recursive: true, force: true})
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
        })
        const file = join(out, path)
        mkdirSync(dirname(file), {recursive: true})
        writeFileSync(file, Buffer.from(result.image, 'base64'))
        changed.push({path, pixels: result.pixels, ...(result.size ? {size: result.size} : {})})
      }
    } finally {
      await browser.close()
    }
  }
  const problems = (side, directory) => {
    const path = join(directory, 'manifest.json')
    return existsSync(path)
      ? JSON.parse(readFileSync(path, 'utf8')).problems.map(problem => `${side}: ${problem}`)
      : [`${side}: no manifest.json`]
  }
  return {
    frames: both.length,
    unchanged: both.length - differing.length,
    changed,
    added,
    removed,
    problems: [...problems('base', base), ...problems('head', head)],
    diffs: differing.length ? out : undefined,
  }
}

/**
 * In the page: how many pixels of two PNGs (base64) differ, and a diff image of them: the head frame dimmed, with the
 * changed pixels in `paint.changed`. Frames of different sizes are compared on the larger of each side, where what only
 * one covers counts as changed, and say both sizes.
 */
async function diffImage({basePng, headPng, paint}) {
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
  for (let index = 0; index < out.data.length; index += rgba) {
    const pixel = head.data.subarray(index, index + rgba)
    if (base.data.subarray(index, index + rgba).some((value, channel) => value !== pixel[channel])) {
      pixels++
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
      'Usage: visual.mjs capture --out DIR [--renderers DIR] [--filter TEXT] [--widths 1280,390] [--themes light,dark] [--workers 4] [--stress]',
    )
    console.error('       visual.mjs compare BASE HEAD --out DIR')
    process.exitCode = 2
  }
}
