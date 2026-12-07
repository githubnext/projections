import {expect, test} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * Job cards drawn with the kit alone: their payloads as code `Facts` with field names as long as an API's, and names
 * that hold status words ("Send Recipient Removed Email"). Nothing in a card is clipped at any width, and a held pane's
 * marks read only status, not a word in an item's name.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let page: Promise<string> | undefined
/** The job page: the kit's styles and the default light theme's tokens, and `job-page.ts` bundled. */
function jobPage() {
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
        lib: {entry: 'browser/job-page.ts', formats: ['iife'], name: 'jobPage', fileName: () => 'jobs.js'},
      },
    })
    const chunks = (Array.isArray(built) ? built : [built]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    const css = chunks
      .flatMap(chunk => (chunk.type === 'asset' && chunk.fileName.endsWith('.css') ? [String(chunk.source)] : []))
      .join('\n')
    const variables = Object.entries(defaultThemeTokens('light'))
      .map(([name, value]) => `--projections-${name}: ${value};`)
      .join('\n')
    return `<!doctype html><html><head><meta name="viewport" content="width=device-width"><style>:root{${variables}} ${css}</style></head><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return page
}

test('a long code label in Facts wraps and nothing in a card is clipped, at every width', async ({page: target}) => {
  await target.setContent(await jobPage())
  const failures: string[] = []
  // Grids of one to four columns, so cards come at every width from a phone's to a wide column's.
  for (let width = 280; width <= 1000; width += 8) {
    await target.evaluate(size => globalThis.showJobs(size, false), width)
    const found = [
      ...(await target.evaluate(() => globalThis.jobClipping())),
      ...(await target.evaluate(() => globalThis.jobBreaks())).map(item => `breaks inside a word at ${item.text}`),
    ]
    failures.push(...found.map(failure => `${width}px: ${failure}`))
  }
  expect(failures).toEqual([])
})

test("a status word in an item's name or a relationship's target is no status mark; a removed card's status is", async ({page: target}) => {
  await target.setContent(await jobPage())
  await target.evaluate(() => globalThis.showJobs(720, true))
  const marks = new Map((await target.evaluate(() => globalThis.jobMarks())).map(mark => [mark.id, mark.words]))
  expect(marks.get('job:send.recipient.removed.email') ?? []).toEqual([])
  expect(marks.get('enqueues:backport->job:send.recipient.removed.email') ?? []).toEqual([])
  expect(marks.get('job:removed.administrator.notifications') ?? []).toEqual([])
  expect(marks.get('job:send.admin.recipient.removed.emails')).toEqual(['Removed'])
})

test('a status word set apart from the text around it is a status mark: after a line break, or in a badge', async ({page: target}) => {
  await target.setContent(await jobPage())
  await target.evaluate(() => globalThis.showJobs(720, false))
  await target.locator('.pk').evaluate(root => {
    const fixture = document.createElement('div')
    fixture.innerHTML = `
      <div data-entity-id="probe:break"><span>Name<br>Removed</span></div>
      <div data-entity-id="probe:badge"><p>holds changes <span style="padding:0 4px;background:green;color:white">Modified</span></p></div>
      <div data-entity-id="probe:block"><span>Name<span style="display:block">Added</span></span></div>
      <div data-entity-id="probe:named"><p>Added fields</p><p>Removed</p></div>`
    root.append(fixture)
  })
  const marks = new Map((await target.evaluate(() => globalThis.jobMarks())).map(mark => [mark.id, mark.words]))
  expect(marks.get('probe:break')).toEqual(['Removed'])
  expect(marks.get('probe:badge')).toEqual(['Modified'])
  expect(marks.get('probe:block')).toEqual(['Added'])
  // A paragraph whose text holds a status word isn't status; one that is only the word is.
  expect(marks.get('probe:named')).toEqual(['Removed'])
})
