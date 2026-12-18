import {test} from 'node:test'
import assert from 'node:assert/strict'
import {
  cardLabelLines,
  cardLabelRuns,
  cardLabelWidth,
  cardTextMetrics,
  comparisonModel,
  cutRuns,
  diffCardText,
  graphCardWidth,
  labelRunLines,
  labelRunsCardWidth,
  labelRunsWidth,
  rowLabelRuns,
} from '../dist/index.js'
import {compare, extraction} from './engine.mjs'

const code = text => ({text, format: 'code'})
const words = text => ({text, format: 'text'})
const text = lines => lines.map(line => line.map(run => run.text).join(''))

test('a row keeps one font per run across its revisions, and code where their formats differ', async () => {
  const graph = items =>
    extraction(
      'graph/v0',
      Object.entries(items).map(([id, item]) => ({id, kind: 'task', ...item})),
    )
  const before = graph({
    words: {label: 'Clean Log Directory', labelFormat: 'text'},
    route: {label: 'GET /users', labelParts: [words('GET '), code('/users')]},
    renamed: {label: 'src/app/main.ts'},
    undeclared: {label: 'Refresh upcoming and missing episodes'},
  })
  const after = graph({
    words: {label: 'Clean Cache Directory', labelFormat: 'text'},
    route: {label: 'GET /orders', labelParts: [words('GET '), code('/orders')]},
    renamed: {label: 'Handles the payload for embeds', labelFormat: 'text'},
    undeclared: {label: 'Refresh upcoming and missing episodes'},
  })
  const model = comparisonModel(before, after, await compare(before, after))
  const runs = rowLabelRuns(model)
  const sides = id => {
    const row = model.entities.find(item => item.id === id)
    return [row.before, row.after].map(runs)
  }
  assert.deepEqual(sides('words'), [[words('Clean Log Directory')], [words('Clean Cache Directory')]])
  assert.deepEqual(sides('route'), [
    [words('GET '), code('/users')],
    [words('GET '), code('/orders')],
  ])
  // A path renamed to a sentence keeps one font for both names: code, as one of them is.
  assert.deepEqual(sides('renamed'), [[code('src/app/main.ts')], [code('Handles the payload for embeds')]])
  // Nothing reads the words: an undeclared label is code, however it reads.
  assert.deepEqual(sides('undeclared')[1], [code('Refresh upcoming and missing episodes')])
  // The renderer's own prose cards are words whole.
  const card = cardLabelRuns({prose: entity => entity.id === 'undeclared', labelRuns: runs})
  assert.deepEqual(card(model.after.entities.find(entity => entity.id === 'undeclared')), [words('Refresh upcoming and missing episodes')])
})

test('runs of one format lay out as a card label in that font always did', () => {
  const label = 'Microsoft.Extensions.Logging.Abstractions'
  for (const [format, advance] of [
    ['code', cardTextMetrics.monoAdvance],
    ['text', cardTextMetrics.labelAdvance],
  ]) {
    for (const [room, lines] of [
      [120, 1],
      [120, 3],
      [400, 2],
    ]) {
      const characters = Math.floor(room / advance)
      assert.deepEqual(text(labelRunLines([{text: label, format}], room, lines)), cardLabelLines(label, characters, lines))
      assert.equal(
        labelRunsCardWidth([{text: label, format}], room, lines),
        cardLabelWidth(label, format === 'code' ? 'mono' : 'label', characters, lines),
      )
    }
  }
})

test('mixed runs keep each run in its font, wrap between pieces and are cut short at either end', () => {
  const runs = [words('Run '), code('user.profile.id'), words(' nightly')]
  assert.equal(labelRunsWidth(runs), 12 * cardTextMetrics.labelAdvance + 15 * cardTextMetrics.monoAdvance)
  const whole = labelRunsWidth(runs)
  assert.deepEqual(labelRunLines(runs, whole, 1), [runs])
  // Wrapped: each line's runs keep their formats, and the lines join to the label.
  const wrapped = labelRunLines(runs, 100, 3)
  assert.ok(wrapped.length > 1)
  assert.equal(text(wrapped).join(''), 'Run user.profile.id nightly')
  for (const line of wrapped) {
    for (const run of line) assert.ok(runs.some(original => original.format === run.format && original.text.includes(run.text)))
  }
  // Cut at the end: the start stays, an ellipsis takes the cut character's font.
  const end = cutRuns(runs, 100)
  assert.equal(end[0].text, 'Run ')
  assert.ok(end.at(-1).text.endsWith('…'))
  assert.ok(labelRunsWidth(end) <= 100)
  // Cut at the start: the end stays.
  const start = cutRuns(runs, 100, 1, 'start')
  assert.ok(start[0].text.startsWith('…'))
  assert.equal(start.at(-1).text, ' nightly')
  assert.ok(labelRunsWidth(start) <= 100)
  // More lines than allowed: the last is cut short.
  const two = labelRunLines([words('Run '), code('user.profile.identifier.value'), words(' every night')], 90, 2)
  assert.equal(two.length, 2)
  assert.ok(two[1].at(-1).text.endsWith('…'))
  // Cut at the start, the last line keeps the label's end, where labels that share a start differ.
  const kept = labelRunLines([words('Run '), code('user.profile.identifier.value.suffix'), words(' every night')], 90, 2, 1, 'start')
  assert.equal(kept.length, 2)
  const last = kept[1].map(run => run.text).join('')
  assert.ok(last.startsWith('…') && last.endsWith(' night'), last)
})

test('a cut reserves its ellipsis in the font of the run it lands in, and never overflows its room', () => {
  // Text then code: after `GET ` (28) only 7 units are left, too few for a code ellipsis (7.5), so the cut moves back
  // into the text run and its ellipsis is drawn, and measured, in that run's font.
  const route = [words('GET '), code('/users')]
  const tight = cutRuns(route, 35)
  assert.deepEqual(tight, [words('GET…')])
  assert.ok(labelRunsWidth(tight) <= 35)
  // Code then text: the cut lands in the text run, whose ellipsis fits in the room left after the code.
  const nightly = [code('/users'), words(' nightly')]
  const sans = cutRuns(nightly, 60)
  assert.deepEqual(sans, [code('/users'), words(' …')])
  assert.ok(labelRunsWidth(sans) <= 60)
  // Every room either run order can be cut to, at either end, fits.
  for (const runs of [route, nightly]) {
    for (const cut of ['end', 'start']) {
      for (let room = 2 * cardTextMetrics.monoAdvance; room < labelRunsWidth(runs); room += 0.5) {
        assert.ok(labelRunsWidth(cutRuns(runs, room, 1, cut)) <= room, `${cut} cut of ${text([runs])} in ${room}`)
      }
    }
  }
})

test('a piece wider than a line is cut on the line it starts, however many lines are left', () => {
  const runs = [words('Run '), code('x'.repeat(100))]
  for (const max of [2, 3]) {
    const lines = labelRunLines(runs, 100, max)
    assert.deepEqual(lines[0], [words('Run ')])
    assert.deepEqual(lines[1], [code(`${'x'.repeat(12)}…`)])
    for (const line of lines) assert.ok(labelRunsWidth(line) <= 100, `${text([line])} in 100`)
  }
})

test('a cut keeps whole graphemes, at either end', () => {
  const runs = [words('Deploy 🚀 target'), code(' /v1')]
  // A lone surrogate is half a character: no cut may leave one.
  const split = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/u
  assert.deepEqual(cutRuns(runs, 63), [words('Deploy …')])
  for (const cut of ['end', 'start']) {
    for (let room = cardTextMetrics.monoAdvance; room < labelRunsWidth(runs); room += 0.5) {
      const kept = text([cutRuns(runs, room, 1, cut)])[0]
      assert.doesNotMatch(kept, split, `${cut} cut in ${room}: ${JSON.stringify(kept)}`)
    }
  }
  // A label that starts with a grapheme wider than its room keeps that grapheme whole.
  assert.deepEqual(cutRuns([words('🚀 go'), code('/v1')], 1), [words('🚀…')])
})

test('a grapheme spanning two runs is kept whole by a cut at either end, and by wrapping', () => {
  // A letter in words and its combining accent in code are one grapheme: no cut or line break goes between them.
  const accent = '\u0301'
  const end = [words('pre e'), code(accent), words(' suffix')]
  assert.deepEqual(cutRuns(end, labelRunsWidth([words('pre e'), code('…')])), [words('pre …')])
  const whole = [words('pre e'), code(accent), words('…')]
  assert.deepEqual(cutRuns(end, labelRunsWidth(whole)), whole)
  const start = [words('prefix e'), code(`${accent} end`)]
  assert.deepEqual(cutRuns(start, labelRunsWidth([code(`…${accent} end`)]), 1, 'start'), [code('… end')])
  // The least a label keeps is whole graphemes too, though they overflow, spanning runs as they do.
  assert.deepEqual(cutRuns([words('x'), code(' nightly')], 1), [words('x…')])
  assert.deepEqual(cutRuns([words('👩'), code('\u200d💻x')], 1), [words('👩'), code('\u200d💻…')])
  assert.deepEqual(cutRuns([code('x🇺'), words('🇸')], 1, 1, 'start'), [code('…🇺'), words('🇸')])
  // Zach's narrow card: the accent stays on the line with its letter.
  const wrapped = [words('pre e'), code(`${accent} end`)]
  assert.deepEqual(labelRunLines(wrapped, labelRunsWidth([words('pre e')]), 3), [
    [words('pre ')],
    [words('e'), code(`${accent} `)],
    [code('end')],
  ])
})

test('a diff card draws a mixed label run by run, each run in its font, and wraps it whole', () => {
  const runs = [words('Run '), code('user.id'), words(' cleanup')]
  const entity = {id: 't', kind: 'task', label: 'Run user.id cleanup'}
  const labelLine = card => card.lines.filter(line => line.className === 'node-label')
  const one = diffCardText({after: entity, labelRuns: () => runs})
  assert.deepEqual(
    labelLine(one).map(line => ({identifier: line.identifier, spans: line.spans})),
    [
      {
        identifier: false,
        spans: [
          {text: 'Run ', format: 'text'},
          {text: 'user.id', format: 'code'},
          {text: ' cleanup', format: 'text'},
        ],
      },
    ],
  )
  // The card is as wide as the label needs run by run, as in the other comparison modes.
  assert.ok(one.width < diffCardText({after: entity}).width)
  // A changed label shows both, struck and added, each run in its font.
  const renamed = diffCardText({
    before: entity,
    after: {...entity, label: 'Run user.email cleanup'},
    labelRuns: item => (item.label === entity.label ? runs : [words('Run '), code('user.email'), words(' cleanup')]),
  })
  assert.deepEqual(
    labelLine(renamed).flatMap(line => line.spans.map(span => `${span.tone}:${span.format}:${span.text}`)),
    ['was:text:Run ', 'was:code:user.id', 'was:text: cleanup', 'now:text:Run ', 'now:code:user.email', 'now:text: cleanup'],
  )
  // On a narrow card it wraps between its runs, each line keeping the runs' fonts, and joins to the label.
  const narrow = diffCardText({after: entity, labelRuns: () => runs, width: 100})
  const lines = labelLine(narrow)
  assert.ok(lines.length > 1)
  assert.equal(lines.map(line => line.spans.map(span => span.text).join('')).join(''), entity.label)
  assert.ok(lines.every(line => line.wrap === 'label-0' && line.spans.every(span => span.format)))
  assert.deepEqual(narrow.cut, [])
  // Without runs a label is one font whole, as before.
  assert.deepEqual(
    labelLine(diffCardText({after: entity, prose: true})).map(line => [line.identifier, line.spans]),
    [[false, [{text: 'Run user.id cleanup'}]]],
  )
})

test('a card is as wide as its mixed label needs, each run in its font', () => {
  const route = {id: 'r', kind: 'route', label: 'GET /users', labelParts: [words('GET '), code('/users')]}
  const row = {id: 'r', after: route, status: 'unchanged'}
  const mixed = graphCardWidth(row, {
    labelRuns: rowLabelRuns({entities: [row], entityRow: {before: new Map(), after: new Map()}, before: {}, after: {}}),
  })
  const allCode = graphCardWidth(row)
  assert.ok(mixed <= allCode)
})

test('a diff card marks the format of a declared label in one format, as the other modes mark it', () => {
  const entity = {id: 't', kind: 'task', label: 'Clean Log Directory'}
  const spans = card => card.lines.filter(line => line.className === 'node-label').flatMap(line => line.spans)
  assert.deepEqual(spans(diffCardText({after: entity, labelRuns: () => [words(entity.label)]})), [
    {text: 'Clean Log Directory', format: 'text'},
  ])
  // Without declared runs a label has no format to mark.
  assert.deepEqual(spans(diffCardText({after: entity})), [{text: 'Clean Log Directory'}])
})

test("a renamed card's revisions share run-by-run fonts when either draws code and text mixed", async () => {
  const {cardLinesLayout} = await import('../dist/react/graph-canvas/card-lines.js')
  const runs = {
    'GET /orders': [words('GET '), code('/orders')],
    'Run user.id cleanup': [words('Run '), code('user.id'), words(' cleanup')],
  }
  const drawing = {
    props: {textScale: 1, labelRuns: entity => runs[entity.label], method: entity => (entity.label.startsWith('GET ') ? 'GET' : undefined)},
    kindOf: () => undefined,
  }
  const before = {id: 'r', kind: 'route', label: 'Run user.id cleanup'}
  const after = {id: 'r', kind: 'route', label: 'GET /orders'}
  // After draws only code past its method's pill; Before mixes words and code, so both are drawn run by run.
  const renamed = cardLinesLayout({id: 'r', before, after, local: 0.5, width: 260, height: 60}, after, drawing, false)
  assert.equal(renamed.mixed, true)
  // Alone, the route's path is one identifier.
  const alone = cardLinesLayout({id: 'r', after, local: 1, width: 260, height: 60}, after, drawing, false)
  assert.equal(alone.mixed, false)
})
