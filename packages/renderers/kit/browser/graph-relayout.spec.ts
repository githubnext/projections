import {expect, test, type Frame, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'
import {defaultThemeTokens} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * A graph canvas whose new scope is laid out again while a switch moves to it (its cards measured again, say) moves on
 * from the frame it drew: no card jumps, and the card kept in place stays where it was on screen. So does one whose new
 * layout lands only after the move has, as on a busy machine (githubnext/projections#1528).
 */
const kit = fileURLToPath(new URL('../', import.meta.url))
const channel = 'graph-relayout-page-channel-0001'

const item = (id: string, version = '1.0.0') => ({id, kind: 'package', label: id, data: {version}})
const link = (from: string, to: string) => ({id: `${from}->${to}`, kind: 'dependency', from, to})
const unchanged = ['alpha', 'beta', 'gamma', 'delta', 'epsilon', 'zeta']
const relationships = [link('app', 'lib'), link('tool', 'lib'), ...unchanged.map(id => link('app', id)), link('zeta', 'lib')]
const extraction = (entities: ReturnType<typeof item>[], links = relationships) => ({
  protocolVersion: 0,
  schema: 'graph/v0',
  entities,
  relationships: links,
})
const same = (id: string, collection = 'entities') => ({
  id,
  collection,
  status: 'unchanged',
  before: [id],
  after: [id],
  correspondence: 'exact',
})
/** The host's `init`: `lib` changed its version and `tool`, added, depends on it; All draws six more packages. */
const init = {
  type: 'init',
  mode: 'comparison',
  comparisonMode: 'diff',
  before: extraction(
    [item('app'), item('lib'), ...unchanged.map(id => item(id))],
    relationships.filter(each => each.from !== 'tool'),
  ),
  after: extraction([item('app'), item('lib', '2.0.0'), item('tool'), ...unchanged.map(id => item(id))]),
  comparison: {
    protocolVersion: 0,
    changes: [
      same('app'),
      {id: 'lib', collection: 'entities', status: 'modified', before: ['lib'], after: ['lib'], correspondence: 'exact'},
      {id: 'tool', collection: 'entities', status: 'added', before: [], after: ['tool'], correspondence: 'none'},
      ...unchanged.map(id => same(id)),
      ...relationships.filter(each => each.from !== 'tool').map(each => same(each.id, 'relationships')),
      {id: 'tool->lib', collection: 'relationships', status: 'added', before: [], after: ['tool->lib'], correspondence: 'none'},
    ],
    steps: [{changes: ['lib', 'tool', 'tool->lib']}],
  },
  projection: {id: 'packages', title: 'Packages', renderer: 'graph'},
  theme: {colorMode: 'light', tokens: defaultThemeTokens('light')},
  reducedMotion: false,
  locale: 'en-US',
}

/** The host page: the renderer in a frame, given `init` and All as its scope; `scopeTo` switches scope. */
const host = (
  renderer: string,
) => `<!doctype html><html><body style="margin:0"><iframe id="renderer" style="width:1000px;height:700px;border:0"></iframe><script>
  const channel = ${JSON.stringify(channel)}
  const frame = document.getElementById('renderer')
  addEventListener('message', event => {
    if (event.source !== frame.contentWindow || event.data?.channel !== channel) return
    if (event.data.type !== 'ready') return
    frame.contentWindow.postMessage({projections: 0, channel, ...${JSON.stringify(init)}}, '*')
    globalThis.scopeTo(false)
  })
  globalThis.scopeTo = changesOnly => frame.contentWindow.postMessage({projections: 0, channel, type: 'filter', query: '', changesOnly, ids: null, scope: null}, '*')
  frame.srcdoc = ${JSON.stringify(renderer).replaceAll('</script', '<\\/script')}
</script></body></html>`

let built: Promise<string> | undefined
function relayoutPage() {
  built ??= (async () => {
    const output = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        cssCodeSplit: false,
        lib: {entry: 'browser/graph-relayout-page.ts', formats: ['iife'], name: 'graphRelayoutPage', fileName: () => 'graph.js'},
      },
    })
    const chunks = (Array.isArray(output) ? output : [output]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    const css = chunks
      .flatMap(chunk => (chunk.type === 'asset' && chunk.fileName.endsWith('.css') ? [String(chunk.source)] : []))
      .join('\n')
    return host(
      `<!doctype html><html><head><style>${css}</style></head><body><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`,
    )
  })()
  return built
}

/** What one frame drew: when, whether the cards' detail was widened yet, and where each card was on screen. */
interface Sample {
  t: number
  suffixed: boolean
  cards: Record<string, {x: number; y: number}>
}

declare global {
  var samples: Sample[]
  var sampling: boolean
}

/** Records every card's place on screen in every frame from now until `sampling` is false. */
const startSampling = (frame: Frame) =>
  frame.evaluate(() => {
    globalThis.samples = []
    globalThis.sampling = true
    const step = (t: number) => {
      const cards: Record<string, {x: number; y: number}> = {}
      for (const element of document.querySelectorAll('[data-entity-id]')) {
        const id = element.getAttribute('data-entity-id')
        if (!id || id.includes('->')) continue
        const box = element.getBoundingClientRect()
        cards[id] = {x: box.x, y: box.y}
      }
      const suffixed = document.querySelector('[data-entity-id="lib"]')?.textContent.includes('-relaid') ?? false
      globalThis.samples.push({t, suffixed, cards})
      if (globalThis.sampling) requestAnimationFrame(step)
    }
    requestAnimationFrame(step)
  })

/**
 * Lays the scope out again (wider cards) as soon as any card has started to move; `hold` keeps that layout back until
 * `pk-test-release` (see graph-relayout-hold.ts).
 */
const relayOutMidMove = (frame: Frame, hold: boolean) =>
  frame.evaluate(
    held =>
      new Promise<void>(resolve => {
        const check = () => {
          const [first, last] = [globalThis.samples[0], globalThis.samples.at(-1)]
          const moving =
            first &&
            last &&
            Object.entries(last.cards).some(([id, at]) => {
              const was = first.cards[id]
              return was && Math.hypot(at.x - was.x, at.y - was.y) > 2
            })
          if (moving) {
            if (held) dispatchEvent(new Event('pk-test-hold'))
            dispatchEvent(new CustomEvent('pk-test-suffix', {detail: '-relaid-with-a-longer-prerelease-tag'}))
            resolve()
          } else requestAnimationFrame(check)
        }
        requestAnimationFrame(check)
      }),
    hold,
  )

declare global {
  var scopeTo: (changesOnly: boolean) => void
}

/** Frames in a row no card moves in for the drawing to be still. */
const stillFrames = 20

/** Resolves once no card has moved on screen for `stillFrames` frames in a row. */
const still = (frame: Frame) =>
  frame.evaluate(
    count =>
      new Promise<void>(resolve => {
        let [last, quiet] = ['', 0]
        const check = () => {
          const now = [...document.querySelectorAll('[data-entity-id]')]
            .map(element => {
              const box = element.getBoundingClientRect()
              return `${element.getAttribute('data-entity-id')}:${box.x.toFixed(1)},${box.y.toFixed(1)}`
            })
            .join(' ')
          quiet = now === last ? quiet + 1 : 0
          last = now
          if (quiet >= count) resolve()
          else requestAnimationFrame(check)
        }
        requestAnimationFrame(check)
      }),
    stillFrames,
  )

/** The graph's scroller, busy while a layout of newer props is laid out. */
const graph = (frame: Frame) => frame.locator('[data-projections-scroll="graph"]')

/**
 * Switches to Changes, lays that scope out again as soon as the cards start to move, and records every frame until the
 * new layout has landed and the drawing is still. With `late`, the new layout lands only once the move has: on a busy
 * machine, laying it out can take longer than the rest of the move does. The index of the last frame drawn before
 * that layout was let land, then (`released`).
 */
async function switchRelaidMidMove(page: Page, late: boolean) {
  await page.setContent(await relayoutPage())
  await expect(page.frameLocator('#renderer').locator('[data-entity-id="lib"]')).toBeVisible()
  const frame = page.frames().find(found => found !== page.mainFrame())
  if (!frame) throw new Error('The host page has no renderer frame')
  // At rest in All before the switch.
  await still(frame)
  await startSampling(frame)
  await page.evaluate(() => globalThis.scopeTo(true))
  await relayOutMidMove(frame, late)
  let released: number | undefined
  if (late) {
    // The move lands while the new layout is held back.
    await still(frame)
    await expect(graph(frame), 'the new layout is still being laid out as the move lands').toHaveAttribute('aria-busy', 'true')
    released = await frame.evaluate(() => {
      dispatchEvent(new Event('pk-test-release'))
      return globalThis.samples.length - 1
    })
  }
  // The new layout has landed, and the drawing has come to rest on it.
  await expect(graph(frame)).not.toHaveAttribute('aria-busy')
  await still(frame)
  const samples = await frame.evaluate(() => {
    globalThis.sampling = false
    return globalThis.samples
  })
  return {samples, released}
}

/** The most any card moves on screen between two frames, px, in a move this small: a jump is many times it. */
const stepLimit = 24
/** How far the card a switch keeps in place may drift on screen, px: rounding. */
const keptDrift = 2

/**
 * Checks a recording of a switch whose scope was laid out again mid-move: a card moved after `from` (the first frame
 * drawn with the new layout's text, or the last before that layout was let land), no card jumped, and the card kept
 * stayed.
 */
function movedOnWithoutJumps(samples: Sample[], from: number) {
  // The cards drawn in every frame: those both scopes draw.
  const ids = Object.keys(samples[0]?.cards ?? {}).filter(id => samples.every(sample => sample.cards[id]))
  const at = (index: number, id: string) => samples[index]?.cards[id] ?? {x: 0, y: 0}
  const apart = (a: {x: number; y: number}, b: {x: number; y: number}) => Math.hypot(a.x - b.x, a.y - b.y)
  const final = samples.length - 1
  expect(
    Math.max(...ids.map(id => apart(at(final, id), at(from, id)))),
    'a card still moved after the scope was laid out again',
  ).toBeGreaterThan(keptDrift)
  const jumps = ids.flatMap(id =>
    samples.slice(1).flatMap((sample, index) => {
      const step = apart(at(index + 1, id), at(index, id))
      return step > stepLimit ? [`${id} ${Math.round(step)} px at ${Math.round(sample.t - (samples[0]?.t ?? 0))} ms`] : []
    }),
  )
  expect(jumps).toEqual([])
  const drift = (id: string) => Math.max(...samples.map((_, index) => apart(at(index, id), at(0, id))))
  expect(Math.min(...ids.map(drift)), 'the card kept in place stays where it was').toBeLessThanOrEqual(keptDrift)
}

test('a scope laid out again mid-move moves on from the frame drawn, the kept card where it was', async ({page}) => {
  const {samples} = await switchRelaidMidMove(page, false)
  const relaid = samples.findIndex(sample => sample.suffixed)
  expect(relaid, 'the scope was laid out again during the recording').toBeGreaterThan(0)
  movedOnWithoutJumps(samples, relaid)
})

test('a scope laid out again mid-move whose layout lands after the move moves on from where it landed', async ({page}) => {
  const {samples, released} = await switchRelaidMidMove(page, true)
  expect(
    samples.findIndex(sample => sample.suffixed),
    'the scope was laid out again during the move',
  ).toBeGreaterThan(0)
  movedOnWithoutJumps(samples, released ?? 0)
})
