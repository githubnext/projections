import {expect, test, type Page} from '@playwright/test'
import {build} from 'vite'
import {fileURLToPath} from 'node:url'

/**
 * In a list, a row only one scope draws (a row, or a fold row standing for a run of them) never stands still while its
 * neighbors slide across it: it travels with them and grows into, or shrinks out of, the gap they open or close. Read at
 * every step of each glide, both ways and reversed partway, no two rows or folds ever show in the same place.
 */
const kit = fileURLToPath(new URL('../', import.meta.url))

let built: Promise<string> | undefined
/** The page: `scope-gaps-page.ts` bundled. */
function gapsPage() {
  built ??= (async () => {
    const output = await build({
      root: kit,
      configFile: false,
      logLevel: 'warn',
      define: {'process.env.NODE_ENV': '"production"'},
      build: {
        write: false,
        minify: true,
        lib: {entry: 'browser/scope-gaps-page.ts', formats: ['iife'], name: 'scopeGapsPage', fileName: () => 'gaps.js'},
      },
    })
    const chunks = (Array.isArray(output) ? output : [output]).flatMap(result => ('output' in result ? result.output : []))
    const script = chunks.flatMap(chunk => (chunk.type === 'chunk' ? [chunk.code] : [])).join('\n')
    return `<!doctype html><html><head><style>.pk-fold { height: 26px; background: #eee } .pk-fold-button { font: inherit; border: 0; background: none }</style></head><body style="margin:0;font:14px monospace"><div id="root"></div><script>${script.replaceAll('</script', '<\\/script')}</script></body></html>`
  })()
  return built
}

/** How many steps each glide is read at. */
const scrubSteps = 240
/** How far through the first glide a reversed switch turns back. */
const turnsAt = 0.35
/** The most two rows may share, CSS px, and the most a row's shown edge may move as a switch turns: rounding only. */
const slack = 0.5

test.beforeEach(async ({page}) => {
  await page.setContent(await gapsPage())
  // Painted, as a page is before the person switches its scope.
  await page.evaluate(
    () =>
      new Promise<void>(resolve => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            resolve()
          })
        })
      }),
  )
})

/**
 * Switches the list to the other scope (`toChanges`) and reads every step of its glide, held still at each: each pair of
 * rows or folds that show in the same place, at what step. With `turn`, the switch is reversed `turnsAt` of the way,
 * and the glide back is read too, with each row whose shown edges moved as it turned.
 */
async function scrub(page: Page, toChanges: boolean, turn: boolean) {
  return page.evaluate(
    ({steps, toChanges: changes, turn: reverse, turnsAt: at, slack: least}) => {
      const glideId = 'projections-view-change'
      /** What shows of each row and fold, top to bottom: its box, less what its clip hides, if it shows at all. */
      const shown = () => {
        const spans: {key: string; top: number; bottom: number}[] = []
        for (const element of document.querySelectorAll('.row, .pk-fold')) {
          const style = getComputedStyle(element)
          if (style.display === 'none' || style.visibility === 'hidden') continue
          let opacity = 1
          for (let each: Element | null = element; each; each = each.parentElement) opacity *= Number(getComputedStyle(each).opacity)
          if (opacity < 0.01) continue
          const box = element.getBoundingClientRect()
          const [cutTop = 0, , cutBottom = cutTop] = /inset\(([^)]*)\)/u.exec(style.clipPath)?.[1]?.split(' ').map(Number.parseFloat) ?? [0]
          const [top, bottom] = [box.top + Math.max(0, cutTop), box.bottom - Math.max(0, cutBottom)]
          if (bottom - top <= least) continue
          spans.push({key: element.getAttribute('data-entity-id') ?? `fold ${element.textContent.trim()}`, top, bottom})
        }
        return spans.toSorted((a, b) => a.top - b.top)
      }
      /** Each pair of `spans` that share more than `least`, named, at `step`. */
      const overlaps = (spans: ReturnType<typeof shown>, step: string) =>
        spans.flatMap((span, index) =>
          spans
            .slice(index + 1)
            .filter(other => Math.min(span.bottom, other.bottom) - Math.max(span.top, other.top) > least)
            .map(
              other =>
                `${step}: ${span.key} (${span.top.toFixed(1)}–${span.bottom.toFixed(1)}) and ${other.key} (${other.top.toFixed(1)}–${other.bottom.toFixed(1)})`,
            ),
        )
      const switchTo = (scoped: boolean) => {
        const before = new Set(document.getAnimations())
        globalThis.scopeGaps.send({type: 'filter', query: '', changesOnly: scoped, ids: null, scope: null})
        globalThis.scopeGaps.render(scoped)
        const glide = document.getAnimations().filter(animation => animation.id === glideId && !before.has(animation))
        const duration = Math.max(0, ...glide.map(animation => Number(animation.effect?.getComputedTiming().duration)))
        return {glide, duration}
      }
      const found: string[] = []
      const read = (glide: Animation[], duration: number, from: number, to: number, label: string) => {
        for (let step = 0; step <= steps; step++) {
          const mix = from + ((to - from) * step) / steps
          for (const animation of glide) animation.currentTime = mix * duration
          found.push(...overlaps(shown(), `${label} ${mix.toFixed(3)}`))
        }
      }
      const first = switchTo(changes)
      const moved: string[] = []
      if (!reverse) read(first.glide, first.duration, 0, 1, 'glide')
      else {
        read(first.glide, first.duration, 0, at, 'glide')
        const turning = new Map(shown().map(span => [span.key, span]))
        const back = switchTo(!changes)
        for (const animation of back.glide) animation.currentTime = 0
        for (const span of shown()) {
          const was = turning.get(span.key)
          if (was && (Math.abs(was.top - span.top) > least || Math.abs(was.bottom - span.bottom) > least)) {
            moved.push(`${span.key} ${was.top.toFixed(1)}–${was.bottom.toFixed(1)} became ${span.top.toFixed(1)}–${span.bottom.toFixed(1)}`)
          }
        }
        read(back.glide, back.duration, 0, 1, 'back')
      }
      for (const animation of document.getAnimations()) animation.finish()
      return {overlaps: found, moved, glided: first.glide.length}
    },
    {steps: scrubSteps, toChanges, turn, turnsAt, slack},
  )
}

for (const toChanges of [false, true]) {
  const direction = toChanges ? 'All to Changes' : 'Changes to All'
  test(`switching ${direction}, no row or fold row ever shows over another`, async ({page}) => {
    if (toChanges) {
      await page.evaluate(() => {
        globalThis.scopeGaps.send({type: 'filter', query: '', changesOnly: false, ids: null, scope: null})
        globalThis.scopeGaps.render(false)
        for (const animation of document.getAnimations()) animation.finish()
      })
    }
    const result = await scrub(page, toChanges, false)
    expect(result.glided, 'the switch glides').toBeGreaterThan(0)
    expect(result.overlaps, 'every step shows each row in a place of its own').toEqual([])
  })

  test(`a switch ${direction} reversed partway turns from what showed, and no row or fold row ever shows over another`, async ({page}) => {
    if (toChanges) {
      await page.evaluate(() => {
        globalThis.scopeGaps.send({type: 'filter', query: '', changesOnly: false, ids: null, scope: null})
        globalThis.scopeGaps.render(false)
        for (const animation of document.getAnimations()) animation.finish()
      })
    }
    const result = await scrub(page, toChanges, true)
    expect(result.moved, 'each row shows where and as much as it did as the switch turns').toEqual([])
    expect(result.overlaps, 'every step shows each row in a place of its own').toEqual([])
  })
}
