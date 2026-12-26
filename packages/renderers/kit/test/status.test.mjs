import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {svgStatusWidth} from '../dist/index.js'
import {SvgChangeStatus} from '../dist/react.js'

const status = props => renderToStaticMarkup(createElement('svg', null, createElement(SvgChangeStatus, {emphasis: 1, y: 30, ...props})))
const words = markup => [...markup.matchAll(/<text[^>]*>([^<]*)<\/text>/gu)].map(match => match[1])
const textX = markup => [...markup.matchAll(/<text x="([-\d.]+)"/gu)].map(match => Number(match[1]))
const upgrade = [{status: 'modified', glyph: '↑', icon: 'upgraded', label: 'Minor upgrade'}]

test('an explanation fits the ordinary status reservation without widening neighboring cards', () => {
  const parts = [{...upgrade[0], label: 'Implementation modified', explainsChange: true}]
  const room = svgStatusWidth([{...upgrade[0], label: 'Modified'}])
  assert.equal(svgStatusWidth(parts), room)
  assert.ok(svgStatusWidth(upgrade) > room)
  const markup = status({change: {status: 'modified'}, parts, x: 0, room})
  assert.match(markup, /data-projections-surface="status"/u)
  assert.match(markup, /<title>Implementation modified<\/title>/u)
})

test("a card's status centres its icon and word together on the band's middle", () => {
  // Outside a browser words are estimated (6.5 a character): an icon (12), its gap (2.5) and the word, centred on x.
  const total = svgStatusWidth(upgrade)
  const centred = status({change: {status: 'modified'}, parts: upgrade, x: 0, anchor: 'middle', room: 168})
  assert.deepEqual(words(centred), ['Minor upgrade'])
  assert.equal(textX(centred)[0], -total / 2 + 12 + 2.5)
  // Two parts stay one centred line.
  const two = [{status: 'renamed', glyph: '→', icon: 'moved', label: 'Moved'}, ...upgrade]
  const both = status({change: {status: 'modified', renamed: true}, parts: two, x: 100, anchor: 'middle', room: 400})
  assert.equal(textX(both)[0], 100 - svgStatusWidth(two) / 2 + 14.5)
  // The default still starts at x.
  assert.equal(textX(status({change: {status: 'added'}, x: 16}))[0], 16 + 14.5)
})

test('a status wider than its band ends in an ellipsis, whole in its tooltip', () => {
  const room = 12 + 2.5 + 6 * 6.5
  const cut = status({change: {status: 'modified'}, parts: upgrade, x: 0, anchor: 'middle', room})
  const [word] = words(cut)
  assert.ok(word.endsWith('…') && 'Minor upgrade'.startsWith(word.slice(0, -1).trimEnd()), word)
  assert.ok(12 + 2.5 + word.length * 6.5 <= room, `${word} fits ${room}`)
  assert.match(cut, /<title>Minor upgrade<\/title>/u)
  // A later part goes before an earlier one is cut.
  const two = [{status: 'renamed', glyph: '→', icon: 'moved', label: 'Moved'}, ...upgrade]
  const first = status({
    change: {status: 'modified', renamed: true},
    parts: two,
    x: 0,
    anchor: 'middle',
    room: 12 + 2.5 + 5 * 6.5 + 10 + 12 + 2.5 + 2 * 6.5,
  })
  assert.deepEqual(words(first)[0], 'Moved')
  assert.ok(words(first)[1].endsWith('…'))
  // Whole words carry no tooltip of their own.
  assert.doesNotMatch(status({change: {status: 'added'}, x: 0, anchor: 'middle', room: 200}), /<title>/u)
})

test('a fitting status breaks its explanation only between words, its icon on the first line', () => {
  const ported = [{status: 'modified', glyph: '~', icon: 'modified', label: 'Modified · ported to Go, same API', explainsChange: true}]
  const baselines = markup => [...markup.matchAll(/<text[^>]* y="([-\d.]+)"/gu)].map(match => Number(match[1]))
  // Estimated at 6.5 a character: 126 holds 14.5 for the icon and 17 characters a line.
  const two = status({change: {status: 'modified'}, parts: ported, x: 0, room: 126, lines: 2})
  assert.deepEqual(words(two), ['Modified · ported', 'to Go, same API'])
  assert.deepEqual(baselines(two), [16, 30])
  // Every line starts after the icon.
  assert.equal(new Set(textX(two)).size, 1)
  assert.doesNotMatch(two, /<title>/u)
  // One line where it fits, in the middle of a band laid out for two.
  assert.deepEqual(baselines(status({change: {status: 'modified'}, parts: ported, x: 0, room: 400, lines: 2})), [23])
  // Out of lines, the last keeps whole words before an ellipsis; a word wider than a line ends the text before it.
  const flag = [{...ported[0], label: 'Modified · behind flag enable_experimental_bulk_processing'}]
  const cut = status({change: {status: 'modified'}, parts: flag, x: 0, room: 170, lines: 2})
  assert.deepEqual(words(cut), ['Modified · behind flag…'])
  assert.match(cut, /<title>Modified · behind flag enable_experimental_bulk_processing<\/title>/u)
  // A last word that fits but leaves no room for the ellipsis isn't cut inside: the line before it ends instead.
  const alphabet = [{...ported[0], label: 'Modified · abcdefghijklmnopqrstuvwxyz more'}]
  assert.deepEqual(words(status({change: {status: 'modified'}, parts: alphabet, x: 0, room: 184.5, lines: 2})), ['Modified…'])
  const one = status({change: {status: 'modified'}, parts: ported, x: 0, room: 140, lines: 1})
  assert.deepEqual(words(one), ['Modified · ported…'])
})

test('a held pane of side by side or swipe emphasizes every change it shows by the host highlighting, unscheduled', async () => {
  const {stepEmphasis} = await import('../dist/index.js')
  const schedule = [{id: 's', entities: ['gone', 'new'], relationships: [], time: 0.5, radius: 0.2, hold: 0.1, travel: 1}]
  const gone = {id: 'gone', status: 'removed'}
  const fresh = {id: 'new', status: 'added'}
  // Animated: at either endpoint a step's change shows no emphasis before (or after) its window.
  assert.equal(stepEmphasis(schedule, 0, 1)(gone), 0)
  // Side by side: Before marks its removals and After its additions, as the host's highlighting says.
  assert.equal(stepEmphasis(schedule, 0, 1, 'before')(gone), 1)
  assert.equal(stepEmphasis(schedule, 1, 1, 'after')(fresh), 1)
  assert.equal(stepEmphasis(schedule, 0, 0, 'before')(gone), 0)
})

test("a change's sign grows on the progress clock, whatever the highlighting; it is whole in the diff and absent in a held pane", async () => {
  const {stepSigns} = await import('../dist/index.js')
  const schedule = [{id: 's', entities: ['gone'], relationships: [], time: 0.5, radius: 0.2, hold: 0.1, travel: 1}]
  const gone = {id: 'gone', status: 'removed'}
  const kept = {id: 'kept', status: 'unchanged'}
  const at = progress => stepSigns(schedule, progress)(gone)
  // Nothing at either endpoint or before the step; whole through the middle of the step, and back to nothing.
  assert.equal(at(0), 0)
  assert.equal(at(1), 0)
  assert.equal(at(0.25), 0)
  assert.equal(at(0.6), 1)
  for (let step = 0; step <= 100; step++) assert.ok(at(step / 100) >= 0 && at(step / 100) <= 1)
  assert.equal(stepSigns(schedule, 0.6)(kept), 0)
  assert.equal(stepSigns(schedule, 1, 'diff')(gone), 1)
  assert.equal(stepSigns(schedule, 0, 'before')(gone), 0)
})

test("each held pane marks only its side's changes: Before removals and changes, After additions and changes", async () => {
  const {paneChange, paneShows, stepEmphasis} = await import('../dist/index.js')
  const changed = {id: 'changed', status: 'modified'}
  const renamed = {id: 'renamed', status: 'unchanged', renamed: true}
  const kept = {id: 'kept', status: 'unchanged'}
  const before = stepEmphasis([], 0, 1, 'before')
  const after = stepEmphasis([], 1, 1, 'after')
  assert.deepEqual(
    [{status: 'removed'}, changed, renamed, {status: 'added'}, kept].map(change => [before(change), after(change)]),
    [
      [1, 0],
      [1, 1],
      [1, 1],
      [0, 1],
      [0, 0],
    ],
  )
  assert.equal(paneShows('removed', 'after'), false)
  assert.equal(paneShows('added', 'after'), true)
  assert.equal(paneChange('added', 'before'), 'unchanged')
  assert.equal(paneChange('modified', 'before'), 'modified')
  // Outside a pane (the diff, a transition) every change is its own.
  assert.equal(paneChange('removed', undefined), 'removed')
})

test('a single extraction reserves no room for change status: no card footer band, no group status cell', async () => {
  const {Comparing, EntityCard, Group} = await import('../dist/react.js')
  const row = {id: 'a', status: 'unchanged'}
  const card = comparing =>
    renderToStaticMarkup(
      createElement(
        Comparing,
        {value: comparing},
        createElement('ul', null, createElement(EntityCard, {id: 'a', label: 'A', onSelect: () => undefined, change: row})),
      ),
    )
  const group = comparing =>
    renderToStaticMarkup(createElement(Comparing, {value: comparing}, createElement(Group, {title: 'G', change: row}, 'body')))
  // In a comparison the band and cell are reserved even while unchanged, so status appearing never moves anything.
  assert.match(card(true), /pk-entity-card-foot/u)
  assert.match(group(true), /pk-group-status/u)
  // An extraction has no status to show: its cards end at their content.
  assert.doesNotMatch(card(false), /pk-entity-card-foot|data-change-footer/u)
  assert.doesNotMatch(card(false), /pk-frame/u)
  assert.doesNotMatch(group(false), /pk-group-status/u)
})

test('a card that states its status in its name row has no footer band, is drawn neutral, and reserves its status cell', async () => {
  const {Comparing, EntityCard} = await import('../dist/react.js')
  const card = (state, mark) =>
    renderToStaticMarkup(
      createElement(
        Comparing,
        {value: true},
        createElement(
          'ul',
          null,
          createElement(EntityCard, {
            id: 'a',
            label: 'A',
            onSelect: () => undefined,
            change: {id: 'a', status: state},
            mark,
            statusPlacement: 'name',
            emphasis: 1,
          }),
        ),
      ),
    )
  assert.doesNotMatch(card('modified'), /pk-entity-card-foot/u)
  assert.match(card('modified'), /class="[^"]*pk-status-in-name/u)
  assert.match(card('modified'), /pk-entity-card-top.*pk-entity-card-status"[^>]*data-change-footer.*Modified/su)
  // While a transition plays, an unchanged card reserves the same cell, so it lays out as a changed one does at either
  // end; in the diff, where its change is fixed, it reserves none, and its name keeps the line.
  assert.doesNotMatch(card('unchanged'), /pk-entity-card-foot/u)
  assert.match(card('unchanged'), /pk-entity-card-status"[^>]*data-change-footer/u)
  assert.doesNotMatch(card('unchanged', 'unchanged'), /pk-entity-card-status/u)
  assert.match(card('modified', 'modified'), /pk-entity-card-status/u)
})
