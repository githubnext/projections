// Temporary diagnostic (to be removed): signature label heights in WebKit on macOS.
import {readFileSync} from 'node:fs'
import {expect, test} from '@playwright/test'
import {extraction, openRenderer} from '@githubnext/projections-renderer-harness/playwright'

test('api/zz-macos-probe: signature label heights', async ({page}, info) => {
  test.skip(!info.project.name.startsWith('webkit'), 'diagnostic')
  const scenarios = JSON.parse(readFileSync(new URL('../../api/scenarios.json', import.meta.url), 'utf8'))
  const sc = scenarios.scenarios.find((s: {id: string}) => s.id === 'signature-insertions')
  const sig = (side: 'before' | 'after') => sc[side].entities.find((e: {id: string}) => e.id === 'make_model').data.signature as string
  const one = (signature: string) => extraction('api/v0', [{id: 'f', kind: 'function', label: 'f', data: {signature}}])
  const variants: [string, string, string][] = [
    ['modified-newline', sig('before'), sig('after')],
    ['unchanged-newline', sig('after'), sig('after')],
    ['modified-semicolon', sig('before').replace('\n', '; '), sig('after').replace('\n', '; ')],
    ['modified-first-overload', sig('before').split('\n')[0] ?? '', sig('after').split('\n')[0] ?? ''],
    ['modified-second-overload', sig('before').split('\n')[1] ?? '', sig('after').split('\n')[1] ?? ''],
    ['unchanged-first-overload', sig('after').split('\n')[0] ?? '', sig('after').split('\n')[0] ?? ''],
  ]
  const report: string[] = []
  for (const [name, was, now] of variants) {
    const renderer = await openRenderer(page, {renderer: 'api', before: one(was), after: one(now), comparisonMode: 'diff'})
    report.push(
      `${name}: ` +
        (await renderer.frame.locator('.api-signature').evaluateAll(pres =>
          pres
            .map(pre => {
              const range = document.createRange()
              range.selectNodeContents(pre)
              const tops = [
                ...new Set(
                  [...range.getClientRects()].filter(r => r.width > 0).map(r => (r.bottom - pre.getBoundingClientRect().top).toFixed(4)),
                ),
              ]
              return `h=${pre.getBoundingClientRect().height.toFixed(4)} pad=${getComputedStyle(pre).paddingTop}/${getComputedStyle(pre).paddingBottom} bottoms=${tops.join(',')}`
            })
            .join(' | '),
        )),
    )
  }
  expect(report.join('\n')).toBe('')
})
