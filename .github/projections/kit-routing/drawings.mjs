// Draws each routed renderer scenario in the revision's own Inspector, as `tools visual-diff` does (its CLI, its built
// renderer bundles, Chromium with the same switches, at its desktop width), and reads what each view draws (page.mjs).
import {readFileSync} from 'node:fs'
import {createRequire} from 'node:module'
import {basename, dirname, join} from 'node:path'
import {pathToFileURL} from 'node:url'
import {
  animationSteps,
  chromiumSwitches,
  frameWidth,
  knownFadesFile,
  knownFadesViewport,
  midway,
  routedRenderers,
  sampleSpacing,
  viewportHeight,
  viewportSlack,
  workers,
} from './constants.mjs'
import {estimateText, presence, readDrawing, readOpacities} from './page.mjs'
import {heldWithin} from '../../../packages/renderers/kit/browser/invariants/scrub.ts'

/**
 * Each document a stage draws: its frame and the frames nested in it (the gallery's examples), with a name each and how
 * present the documents around it draw it (`presence` of each frame element, multiplied down), so an example faded out
 * with its card fades its routes too.
 */
async function documents(stage) {
  const top = await (await stage.iframe.elementHandle())?.contentFrame()
  if (!top) throw new Error('The stage has no renderer frame')
  const found = []
  const walk = async (frame, name, shown) => {
    found.push({frame, name, shown})
    let index = 0
    for (const child of frame.childFrames()) {
      // Named by the item that holds it (a gallery's scenario, by its `data-entity-id`), which stays the same while a
      // scrub recreates the frames; else by its label, else by its place.
      const element = await child.frameElement()
      const own = await element.evaluate(
        node => node.closest('[data-entity-id]')?.getAttribute('data-entity-id') ?? node.getAttribute('aria-label') ?? node.title,
      )
      await walk(child, `${name}${name ? '/' : ''}${own || `frame ${index}`}`, shown * (await element.evaluate(presence)))
      index++
    }
  }
  await walk(top, '', 1)
  return found
}

/** What a stage draws now: its routes, placed and hidden labels, across its documents, keys prefixed by document. */
async function drawn(stage) {
  const result = {routes: [], placed: [], hidden: [], cards: []}
  for (const {frame, name, shown} of await documents(stage)) {
    const prefix = name ? `${name}/` : ''
    const read = await frame.evaluate(readDrawing, sampleSpacing)
    // A nested document's keys and card IDs are its own: two examples may both draw `web → orders`.
    const scoped = id => (id === undefined ? undefined : prefix + id)
    result.routes.push(
      ...read.routes.map(route => ({
        ...route,
        key: prefix + route.key,
        from: scoped(route.from),
        to: scoped(route.to),
        mergedInto: scoped(route.mergedInto),
        opacity: route.opacity * shown,
        drawing: `${name}#${route.drawing}`,
      })),
    )
    result.placed.push(...read.placed.map(label => ({...label, key: prefix + label.key})))
    result.cards.push(...read.cards.map(card => ({...card, id: scoped(card.id), drawing: `${name}#${card.drawing}`})))
    result.hidden.push(...read.hidden.map(key => prefix + key))
  }
  return result
}

/** Each routed relationship's opacity across the stage's documents, by prefixed key. */
async function opacities(stage) {
  const result = {}
  for (const {frame, name, shown} of await documents(stage)) {
    const prefix = name ? `${name}/` : ''
    for (const [key, value] of Object.entries(await frame.evaluate(readOpacities))) result[prefix + key] = value * shown
  }
  return result
}

/** The views of a scenario that are drawn as still pictures, as `tools visual-diff` loads them (`visual-frames.mjs`). */
function stillViews(subject, modes) {
  if (subject !== 'comparison') return [{name: 'drawn', load: {progress: 1}}]
  const views = []
  const paned = modes.find(mode => mode === 'side-by-side' || mode === 'swipe')
  if (paned) {
    views.push({name: 'before', load: {progress: 0, highlighting: 1, comparisonMode: paned, pane: 'before'}})
    views.push({name: 'after', load: {progress: 1, highlighting: 1, comparisonMode: paned, pane: 'after'}})
  }
  if (modes.includes('diff')) views.push({name: 'diff', load: {progress: 1, comparisonMode: 'diff'}})
  return views
}

/**
 * Draws one scenario: each still view, and for an animated comparison every 1% step from progress 0 to 1, recording
 * each routed relationship's opacity at each step and what is drawn halfway.
 */
async function drawScenario(page, inspector, openStage, key) {
  const open = load => openStage(page, inspector, {scenario: key, width: frameWidth, ...load})
  const first = await open({progress: 1})
  const subject = first.subject.mode
  const declared = (await first.state()).capabilities?.comparisonModes
  const modes = declared?.length ? declared : ['animated', 'side-by-side', 'swipe']
  const views = {}
  for (const view of stillViews(subject, modes)) {
    const stage = await open(view.load)
    await stage.measure('settle')
    views[view.name] = await drawn(stage)
  }
  const scenario = {key, subject, views}
  if (subject === 'comparison' && modes.includes('animated')) {
    const stage = await open({progress: 0, comparisonMode: 'animated'})
    await stage.measure('settle')
    const steps = []
    // Where the layouts hold still (either end, and each step): drawn in full, for the round-card exception (rows.mjs).
    const holds = [0, ...(await stage.state()).steps, 1]
    const held = []
    for (let step = 0; step <= animationSteps; step++) {
      const progress = step / animationSteps
      await stage.seek(progress)
      steps.push(await opacities(stage))
      if (progress === midway) scenario.midway = await drawn(stage)
      if (holds.some(hold => Math.abs(hold - progress) < heldWithin)) held.push({progress, ...(await drawn(stage))})
    }
    scenario.steps = steps
    scenario.held = held
  }
  return scenario
}

/** Whether an error says the page's renderer process died, as a scenario can make it under memory pressure. */
const crashed = error => /Target crashed|Target closed|has been closed/u.test(error instanceof Error ? error.message : String(error))

/**
 * Runs `draw` in a page of its own, closed after: each scenario starts with a fresh document. When the page's renderer
 * process dies, once more in another.
 */
async function inFreshPage(context, draw) {
  for (let attempt = 0; ; attempt++) {
    const page = await context.newPage()
    try {
      return await draw(page)
    } catch (error) {
      if (attempt > 0 || !crashed(error)) throw error
    } finally {
      await page.close().catch(() => undefined)
    }
  }
}

/** The scenario keys of the routed renderers' scenarios files, stress scenarios left out, `filter` kept. */
function scenarioKeys(fixtures, scenarioKeysOf, stress, filter) {
  return fixtures
    .filter(path => routedRenderers.includes(basename(dirname(path))))
    .flatMap(path => scenarioKeysOf(path))
    .filter(key => !stress.has(key) && (!filter || key.includes(filter)))
}

/**
 * Draws every routed scenario of the checkout at `root` and resolves with what each draws. `estimate` measures edge
 * label text with the kit's estimate outside a browser instead of the page's font (`estimateText`), to compare the two.
 * `cli` serves the Inspector instead of the checkout's own CLI, as `tools visual-diff` draws a base revision's bundles;
 * `builtOnly` draws only the scenarios of renderers built in the checkout, to compare a partly built one.
 */
export async function drawScenarios(root, {filter, estimate = false, builtOnly = false, cli: inspectorCli, log = () => undefined} = {}) {
  const harness = join(root, 'packages/renderers/harness/scripts/inspector.mjs')
  const {cli, inspectorArguments, stressScenarios} = await import(pathToFileURL(harness).href)
  const {fixtures: all, bundles, unbuilt} = inspectorArguments(join(root, 'packages/renderers'))
  if (unbuilt.length && !builtOnly) {
    throw new Error(`Build the renderers first (npm run tools -- build packages/cli): ${unbuilt.join(', ')} unbuilt`)
  }
  // With `builtOnly`, only the scenarios of renderers whose bundle is built.
  const fixtures = builtOnly ? all.filter(path => bundles.includes(join(dirname(path), 'dist'))) : all
  // The checkout's own stage helpers and the Playwright its harness installs, which they share: one copy of each.
  const testing = join(root, 'packages/renderers/testing/dist/playwright/index.js')
  const {openStage, scenarioKeys: scenarioKeysOf, startInspector} = await import(pathToFileURL(testing).href)
  const {chromium} = createRequire(join(root, 'packages/renderers/harness/package.json'))('@playwright/test')
  const keys = scenarioKeys(fixtures, scenarioKeysOf, stressScenarios, filter)
  const browser = await chromium.launch({args: chromiumSwitches})
  try {
    const context = await browser.newContext({viewport: {width: frameWidth + viewportSlack, height: viewportHeight}})
    if (estimate) {
      // The kit's constants aren't one of its entry points: read from its build, as the kit itself is.
      const constants = join(root, 'packages/renderers/kit/dist/constants/react.js')
      const {edgeLabelMetrics} = await import(pathToFileURL(constants).href)
      await context.addInitScript(estimateText, edgeLabelMetrics.advance)
    }
    const inspector = await startInspector({fixtures, renderers: bundles, cli: inspectorCli ?? cli, cwd: root})
    try {
      const results = new Map()
      const queue = [...keys]
      await Promise.all(
        Array.from({length: Math.min(workers, keys.length)}, async () => {
          for (let key = queue.shift(); key !== undefined; key = queue.shift()) {
            log(`drawing ${key}`)
            results.set(key, await inFreshPage(context, page => drawScenario(page, inspector, openStage, key)))
          }
        }),
      )
      return keys.map(key => results.get(key))
    } finally {
      await inspector.close()
    }
  } finally {
    await browser.close()
  }
}

/**
 * The known fades (`knownFadesFile`) of the revision at `root` that apply at this viewport, by scenario key then edge
 * key: each one's reason. None when the revision has no such file. Scenarios this projection doesn't draw (the kit's
 * own scrub pairs, `kit/<name>`) are never read.
 */
export function knownFades(root) {
  let document
  try {
    document = JSON.parse(readFileSync(join(root, knownFadesFile), 'utf8'))
  } catch (error) {
    if (error.code === 'ENOENT') return new Map()
    throw error
  }
  // An entry measured at other viewports only (`viewports`) doesn't apply to a drawing at this one.
  const applies = entry => !Array.isArray(entry.viewports) || entry.viewports.includes(knownFadesViewport)
  return new Map(
    Object.entries(document.scenarios ?? {}).map(([scenario, edges]) => [
      scenario,
      new Map(
        Object.entries(edges)
          .filter(([, entry]) => applies(entry))
          .map(([key, entry]) => [key, entry.reason]),
      ),
    ]),
  )
}

/**
 * Each scenario's renderer and its relationships (`{kind, from, to}`) by ID, by scenario key, from the routed renderers'
 * scenarios files and their fixtures.
 */
export function scenarioSources(root) {
  const sources = new Map()
  for (const directory of routedRenderers) {
    const folder = join(root, 'packages/renderers', directory)
    const document = JSON.parse(readFileSync(join(folder, 'scenarios.json'), 'utf8'))
    for (const scenario of document.scenarios ?? []) {
      const relationships = new Map()
      for (const source of [scenario.extraction, scenario.before, scenario.after].filter(Boolean)) {
        // A scenario names a fixture file, or holds its extraction inline.
        const extraction = typeof source === 'string' ? JSON.parse(readFileSync(join(folder, source), 'utf8')) : source
        for (const {id, kind, from, to} of extraction.relationships ?? []) relationships.set(id, {kind, from, to})
      }
      sources.set(`${directory}/${scenario.id}`, {renderer: scenario.renderer ?? document.renderer ?? directory, relationships})
    }
  }
  return sources
}
