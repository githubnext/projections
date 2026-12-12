import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A `GraphCanvas` whose renderer passes inline callbacks, a new function for each on every render, settles: it lays the
 * graph out, the shell acknowledges the paint, and nothing renders again. The shell renders the renderer again whenever
 * the canvas releases its paint gate, so a canvas that laid out again for every new but equivalent callback never did.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const channel = 'graph-callbacks-page-channel-0001'
/** Painted frames a settled canvas renders nothing in. */
const settleFrames = 60

const item = (id: string, version: string) => ({id, kind: 'package', label: id, data: {version}})
const extraction = (entities: ReturnType<typeof item>[]) => ({
  protocolVersion: 0,
  schema: 'graph/v0',
  entities,
  relationships: [{id: 'app->lib', kind: 'dependency', from: 'app', to: 'lib'}],
})
/** The host's `init`: a diff where `lib` changed its version and `tool` was added. */
const init = {
  type: 'init',
  mode: 'comparison',
  comparisonMode: 'diff',
  before: extraction([item('app', '1.0.0'), item('lib', '1.0.0')]),
  after: extraction([item('app', '1.0.0'), item('lib', '2.0.0'), item('tool', '1.0.0')]),
  comparison: {
    protocolVersion: 0,
    changes: [
      {id: 'app', collection: 'entities', status: 'unchanged', before: ['app'], after: ['app'], correspondence: 'exact'},
      {id: 'lib', collection: 'entities', status: 'modified', before: ['lib'], after: ['lib'], correspondence: 'exact'},
      {id: 'tool', collection: 'entities', status: 'added', before: [], after: ['tool'], correspondence: 'none'},
      {
        id: 'app->lib',
        collection: 'relationships',
        status: 'unchanged',
        before: ['app->lib'],
        after: ['app->lib'],
        correspondence: 'exact',
      },
    ],
    steps: [{changes: ['lib', 'tool']}],
  },
  projection: {id: 'packages', title: 'Packages', renderer: 'graph'},
  theme: {colorMode: 'light', tokens: defaultThemeTokens('light')},
  reducedMotion: true,
  locale: 'en-US',
}

/** The host page: the renderer's document in a frame, answering its `ready` with `init` and counting its `rendered`. */
const host = (renderer: string) => `<!doctype html><html><body><iframe id="renderer" style="width:800px;height:600px"></iframe><script>
  const channel = ${JSON.stringify(channel)}
  const frame = document.getElementById('renderer')
  globalThis.renderedSent = 0
  addEventListener('message', event => {
    if (event.source !== frame.contentWindow || event.data?.channel !== channel) return
    if (event.data.type === 'rendered') globalThis.renderedSent++
    if (event.data.type === 'ready') frame.contentWindow.postMessage({projections: 0, channel, ...${JSON.stringify(init)}}, '*')
  })
  frame.srcdoc = ${JSON.stringify(renderer).replaceAll('</script', '<\\/script')}
</script></body></html>`

declare global {
  var renderedSent: number
}

let page: Promise<string> | undefined
function callbacksPage() {
  page ??= (async () => {
    const built = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        cssCodeSplit: false,
        lib: {entry: 'browser/graph-callbacks-page.ts', formats: ['iife'], name: 'graphCallbacksPage', fileName: () => 'graph.js'},
      },
    })
    const chunks = (Array.isArray(built) ? built : [built]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    const css = chunks
      .flatMap(chunk => (chunk.type === 'asset' && chunk.fileName.endsWith('.css') ? [String(chunk.source)] : []))
      .join('\n')
    return host(
      `<!doctype html><html><head><style>${css}</style></head><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`,
    )
  })()
  return page
}

test('a graph canvas given new but equivalent callbacks on every render settles once laid out', async ({page: target}) => {
  await target.setContent(await callbacksPage())
  const renderer = target.frameLocator('#renderer')
  await expect(renderer.locator('[data-entity-id="lib"]')).toBeVisible()
  await expect.poll(() => target.evaluate(() => globalThis.renderedSent)).toBeGreaterThan(0)
  const frame = target.frames().find(found => found !== target.mainFrame())
  if (!frame) throw new Error('The host page has no renderer frame')
  // Painted frames enough for several layouts: a canvas that lays out again for each new callback renders on and on.
  const renders = await frame.evaluate(async count => {
    const start = globalThis.graphRenders
    for (let painted = 0; painted < count; painted++) {
      await new Promise<void>(resolve => {
        requestAnimationFrame(() => {
          resolve()
        })
      })
    }
    return globalThis.graphRenders - start
  }, settleFrames)
  expect(renders).toBe(0)
})

test('a graph canvas lays out again when a callback returns something else', async ({page: target}) => {
  await target.setContent(await callbacksPage())
  const renderer = target.frameLocator('#renderer')
  await expect(renderer.locator('[data-entity-id="tool"]')).toContainText('1.0.0')
  const frame = target.frames().find(found => found !== target.mainFrame())
  if (!frame) throw new Error('The host page has no renderer frame')
  await frame.evaluate(() => dispatchEvent(new CustomEvent('pk-test-suffix', {detail: '-beta'})))
  // The diff card's text follows the callback's new answer, though the model is the same.
  await expect(renderer.locator('[data-entity-id="tool"]')).toContainText('1.0.0-beta')
})
