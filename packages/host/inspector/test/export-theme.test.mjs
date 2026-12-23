// The theme seed an exported page takes (`export/theme.ts`): its URL's over the one written into it, mode by mode.
import assert from 'node:assert/strict'
import {test} from 'node:test'
import {exportThemeSeed} from '../dist/ui/export/theme.js'

const written = {light: {background: '#f7f6f3', sans: 'Inter'}, dark: {background: '#1f1e1c'}}
const search = seed => `?${new URLSearchParams({theme: JSON.stringify(seed)})}`

test('a page takes the seed written into it, and none without one', () => {
  assert.deepEqual(exportThemeSeed(written, ''), {seed: written})
  assert.deepEqual(exportThemeSeed(undefined, ''), {})
  assert.deepEqual(exportThemeSeed(undefined, '?mode=animated'), {})
})

test("a seed in the page's URL overrides the written one, mode by mode", () => {
  const linked = {dark: {background: '#000000', accent: '#346bf1'}}
  assert.deepEqual(exportThemeSeed(written, search(linked)), {seed: {light: written.light, dark: linked.dark}})
  assert.deepEqual(exportThemeSeed(undefined, search(linked)), {seed: linked})
})

test("a seed in the page's URL that isn't valid is ignored whole, saying why", () => {
  assert.deepEqual(exportThemeSeed(written, search({dark: {background: 'url(x)'}})), {
    seed: written,
    ignored: "theme.dark.background isn't a color: use #rgb, #rrggbb, #rrggbbaa, rgb() or rgba()",
  })
  const {seed, ignored} = exportThemeSeed(undefined, '?theme=dark')
  assert.equal(seed, undefined)
  assert.match(ignored, /isn't JSON/u)
})
