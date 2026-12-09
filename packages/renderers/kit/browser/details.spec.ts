import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A kit renderer's own details of its selection (`MountOptions.details`): the shell sends them to the host whenever
 * the selection changes, from the host or from the renderer, once each, and says it has none for an item it doesn't
 * describe.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const channel = 'details-page-channel-0001'

const rule = (id: string, data: {covers: string[]; model: string}) => ({id, kind: 'rule', label: id, data})
const extraction = (rules: ReturnType<typeof rule>[]) => ({protocolVersion: 0, schema: 'graph/v0', entities: rules, relationships: []})
/** The host's `init`: a comparison where `push` changed a clause and its model, and `plain` was added. */
const init = {
  type: 'init',
  mode: 'comparison',
  before: extraction([rule('push', {covers: ['Asks first', 'Never force-pushes'], model: 'gpt-4'})]),
  after: extraction([
    rule('push', {covers: ['Asks first, always', 'Never force-pushes'], model: 'gpt-5'}),
    rule('plain', {covers: [], model: 'gpt-5'}),
  ]),
  comparison: {
    protocolVersion: 0,
    changes: [
      {id: 'push', collection: 'entities', status: 'modified', before: ['push'], after: ['push'], correspondence: 'exact'},
      {id: 'plain', collection: 'entities', status: 'added', before: [], after: ['plain'], correspondence: 'none'},
    ],
    steps: [{changes: ['push', 'plain']}],
  },
  projection: {id: 'rules', title: 'Rules', renderer: 'rules'},
  theme: {colorMode: 'light', tokens: defaultThemeTokens('light')},
  reducedMotion: true,
  locale: 'en-US',
}

/**
 * The host page: the renderer's document in a frame, answering its `ready` with `init`, recording each `details` it
 * posts (`detailsSent`) and sending it what a spec asks (`hostSends`).
 */
const host = (renderer: string) => `<!doctype html><html><body><iframe id="renderer" style="width:600px;height:400px"></iframe><script>
  const channel = ${JSON.stringify(channel)}
  const frame = document.getElementById('renderer')
  globalThis.detailsSent = []
  globalThis.hostSends = message => frame.contentWindow.postMessage({projections: 0, channel, ...message}, '*')
  addEventListener('message', event => {
    if (event.source !== frame.contentWindow || event.data?.channel !== channel) return
    if (event.data.type === 'details') globalThis.detailsSent.push({id: event.data.id, sections: event.data.sections})
    if (event.data.type === 'ready') globalThis.hostSends(${JSON.stringify(init)})
  })
  frame.srcdoc = ${JSON.stringify(renderer).replaceAll('</script', '<\\/script')}
</script></body></html>`

declare global {
  var detailsSent: {id: string; sections: unknown[]}[]
  var hostSends: (message: Record<string, unknown>) => void
}

let page: Promise<string> | undefined
function detailsPage() {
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
        lib: {entry: 'browser/details-page.ts', formats: ['iife'], name: 'detailsPage', fileName: () => 'details.js'},
      },
    })
    const chunks = (Array.isArray(built) ? built : [built]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    return host(
      `<!doctype html><html><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`,
    )
  })()
  return page
}

test("the shell sends the host its renderer's details of each selection, in the kit's change vocabulary", async ({page: target}) => {
  await target.setContent(await detailsPage())
  const renderer = target.frameLocator('#renderer')
  await expect(renderer.locator('[data-entity-id="push"]')).toBeVisible()
  // The host selects an item: its details come back, its clauses diffed and its model changed.
  await target.evaluate(() => globalThis.hostSends({type: 'select', id: 'push'}))
  await expect.poll(() => target.evaluate(() => globalThis.detailsSent.length)).toBe(1)
  expect(await target.evaluate(() => globalThis.detailsSent[0])).toEqual({
    id: 'push',
    sections: [
      {
        title: 'Covers',
        items: [
          {type: 'line', text: 'Asks first, always', change: 'modified', before: 'Asks first'},
          {type: 'line', text: 'Never force-pushes'},
        ],
      },
      {items: [{type: 'field', label: 'Model', value: 'gpt-5', font: 'code', change: 'modified', before: 'gpt-4'}]},
    ],
  })
  // A selection made in the renderer is described too; an item it doesn't describe has no sections.
  await renderer.locator('[data-entity-id="plain"]').click()
  await expect.poll(() => target.evaluate(() => globalThis.detailsSent.at(-1))).toEqual({id: 'plain', sections: []})
  // The same selection again sends nothing new: the next report is the next selection's.
  const sent = await target.evaluate(() => globalThis.detailsSent.length)
  await target.evaluate(() => globalThis.hostSends({type: 'select', id: 'plain'}))
  await target.evaluate(() => globalThis.hostSends({type: 'select', id: 'push'}))
  await expect.poll(() => target.evaluate(() => globalThis.detailsSent.at(-1)?.id)).toBe('push')
  expect(await target.evaluate(() => globalThis.detailsSent.length)).toBe(sent + 1)
  // A new document clears the host's report: the same details are sent again for it.
  await target.evaluate(document => {
    globalThis.hostSends(document)
    globalThis.hostSends({type: 'select', id: 'push'})
  }, init)
  await expect.poll(() => target.evaluate(() => globalThis.detailsSent.length)).toBe(sent + 2)
  expect(await target.evaluate(() => globalThis.detailsSent.at(-1)?.id)).toBe('push')
})
