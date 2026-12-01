import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {Chip, Chips} from '../dist/react.js'
import {plain} from './markup.mjs'

const html = element => renderToStaticMarkup(element)
const chip = props => html(createElement(Chip, props))

test('a chip is a dot, a monospace label and trailing content, in that order', () => {
  const markup = chip({label: 'bash', dot: 'var(--projections-chart-1)', children: '×3', tone: 'quiet'})
  assert.match(
    markup,
    /^<span class="pk-chip"><span class="pk-chip-body"><span class="pk-chip-dot" style="background:var\(--projections-chart-1\)" aria-hidden="true"><\/span><span class="pk-chip-label pk-label" data-projections-identifier="" data-projections-tone="quiet">bash<\/span><span class="pk-chip-trailing pk-label">×3<\/span><\/span><\/span>$/u,
  )
  assert.doesNotMatch(chip({label: 'Reads files', font: 'text'}), /data-projections-identifier/u)
  // Without its own emphasis a chip follows the item around it.
  assert.doesNotMatch(chip({label: 'x', change: 'added'}), /--emphasis/u)
})

test('a changed chip is painted in its hue, or only signed and said when it leaves with its owner', () => {
  assert.match(
    chip({label: 'x', change: 'modified', emphasis: 0.4}),
    /data-change="modified" data-chip-change="modified" style="--emphasis:0.4"/u,
  )
  const unpainted = chip({label: 'x', change: 'removed', paint: false, sign: true})
  assert.doesNotMatch(unpainted, /data-change=/u)
  assert.match(unpainted, /data-chip-change="removed"/u)
  assert.equal(plain(unpainted), '−Removed: x')
})

test('a selectable chip is a part, or a unit of its own', () => {
  assert.match(
    chip({label: 'x', id: 'tool:x', onSelect: () => undefined}),
    /^<button type="button" class="pk-chip pk-part" data-entity-id="tool:x"/u,
  )
  const unit = chip({label: 'x', id: 'tool:x', onSelect: () => undefined, unit: true, selected: true})
  assert.match(
    unit,
    /^<button type="button" class="pk-chip selected" data-entity-id="tool:x" data-projections-unit="" aria-pressed="true">/u,
  )
})

test("a chip with a status reserves its tab's width and hangs the tab under it, fading with emphasis", () => {
  const status = {status: 'added'}
  const shown = chip({label: 'ls', change: 'added', status, emphasis: 1})
  assert.match(
    shown,
    /^<span class="pk-chip"[^>]*><span class="pk-chip-reserve" aria-hidden="true"><span class="pk-status-tab-room" aria-hidden="true"><span class="pk-status-tab pk-region" data-change="added"/u,
  )
  assert.match(
    shown,
    /<\/span><span class="pk-status-tab-room" aria-hidden="true"><span class="pk-status-tab pk-region" data-change="added" style="opacity:1">/u,
  )
  // At an endpoint the tab is gone but its width is still reserved, so the chip keeps one width.
  const settled = chip({label: 'ls', change: 'added', status, emphasis: 0, paint: false})
  assert.match(settled, /pk-chip-reserve.*pk-status-tab pk-region/su)
  assert.match(settled, /<span class="pk-status-tab-room" aria-hidden="true"><\/span><\/span>$/u)
})

test('chips are a list, with room for status tabs when asked', () => {
  const markup = html(
    createElement(Chips, {label: 'Tools', tabs: true}, createElement(Chip, {label: 'a'}), null, createElement(Chip, {label: 'b'})),
  )
  assert.match(markup, /^<ul class="pk-chips" aria-label="Tools" data-tabs=""><li class="pk-chip-item"><span class="pk-chip"/u)
  assert.equal(markup.match(/<li /gu).length, 2)
  const css = readFileSync(new URL('../styles/chips.css', import.meta.url), 'utf8')
  assert.match(css, /\.pk-chips\[data-tabs\] \{[^}]*padding-bottom: var\(--pk-tab-height\);/u)
  // The tab squares the chip's own corner, not the card radius.
  const regions = readFileSync(new URL('../styles/regions.css', import.meta.url), 'utf8')
  assert.match(regions, /--pk-tab-corner: calc\(var\(--pk-chip-radius, var\(--projections-radius\)\)/u)
})

test('a chip says its status tab in words, and without its own emphasis fades the tab with the item around it', () => {
  const renamed = chip({label: 'x', change: 'modified', status: {status: 'modified', renamed: true}})
  assert.match(renamed, /<span class="sr-only">Renamed and modified: <\/span>/u)
  assert.match(renamed, /data-chip-inherits=""/u)
  assert.match(
    chip({label: 'x', status: {status: 'added'}}),
    /<span class="sr-only">Added: <\/span>/u,
    'a status says itself without a change',
  )
  assert.doesNotMatch(chip({label: 'x', change: 'added', status: {status: 'added'}, emphasis: 0.5}), /data-chip-inherits/u)
  const css = readFileSync(new URL('../styles/chips.css', import.meta.url), 'utf8')
  assert.match(css, /\.pk-chip\[data-chip-inherits\] > \.pk-status-tab-room \{\n {2}opacity: var\(--emphasis, 1\);/u)
})
