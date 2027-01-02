// The generated font metrics against the fonts themselves: `bundledTextWidth`, which sums them, measures labels as
// fontkit shapes them (npm run check:font-shaping runs it, on the built renderer SDK).
import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import test from 'node:test'
import * as fontkit from 'fontkit'
import {bundledTextWidth} from '../../packages/renderers/sdk/dist/presentation.js'

/** A label's width as fontkit shapes it in the vendored face, at 12 px, with a browser's default features. */
async function shaper(file, weight) {
  const font = fontkit
    .create(await readFile(new URL(`../../packages/renderers/sdk/vendor/fonts/${file}`, import.meta.url)))
    .getVariation({wght: weight})
  return (text, features = {}) =>
    (font.layout(text, features).positions.reduce((sum, position) => sum + position.xAdvance, 0) / font.unitsPerEm) * 12
}

const labels = [
  'storefront-actuator',
  'Storefront.Plugin.DiscountRules.CustomerSegments',
  'illicit little lists',
  'MMMM WWWW',
  'office fifty tiffany',
  'OrderFulfillmentServiceImplementation',
  'aws_cloudwatch_metric_alarm.high_latency',
  '(?:www|mobile|m)\\.',
  'Café Müller — 3.11',
]

test('the bundled faces measure within half a pixel of the font itself, kerning and ligatures included', async () => {
  for (const [face, file] of [
    ['sans', 'projector-sans.woff2'],
    ['mono', 'projector-mono.woff2'],
  ]) {
    for (const weight of [400, 500, 600, 700]) {
      const shaped = await shaper(file, weight)
      for (const label of labels) {
        const measured = bundledTextWidth(label, {face, size: 12, weight})
        assert.ok(Math.abs(measured - shaped(label)) < 0.5, `${face} ${weight} "${label}": ${measured} vs ${shaped(label)}`)
      }
    }
  }
})

test('tabular figures measure as the font draws each one, at every weight, a run of ten as well as one', async () => {
  for (const weight of [400, 500, 600, 700]) {
    const shaped = await shaper('projector-sans.woff2', weight)
    for (const digit of '0123456789') {
      const run = digit.repeat(10)
      const measured = bundledTextWidth(run, {face: 'sans', size: 12, weight, numbers: 'tabular'})
      assert.ok(Math.abs(measured - shaped(run, {tnum: true})) < 0.5, `${weight} "${run}": ${measured} vs ${shaped(run, {tnum: true})}`)
    }
    const mixed = '1,111 of 9,999'
    const measured = bundledTextWidth(mixed, {face: 'sans', size: 12, weight, numbers: 'tabular'})
    assert.ok(Math.abs(measured - shaped(mixed, {tnum: true})) < 0.5, `${weight} "${mixed}"`)
  }
})
