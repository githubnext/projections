import {test} from 'node:test'
import assert from 'node:assert/strict'
// `npm test` compiles src/ (without the browser entry) to this cache directory first.
import {
  createTextSizer,
  defaultChrome,
  estimateText,
  segments,
  subsegments,
  textMetrics,
  withoutStatus,
  wrapCut,
  wrapText,
} from '../node_modules/.cache/test/text.js'
import {cardHeight, rowGeometry} from '../node_modules/.cache/test/geometry.js'

const mono = text => text.length * 8

test('names break after separators first, then at case and digit changes, and rejoin to themselves', () => {
  assert.deepEqual(segments('loan_member_due'), ['loan_', 'member_', 'due'])
  assert.deepEqual(segments('OrderStatus'), ['OrderStatus'])
  assert.deepEqual(subsegments('OrderStatus'), ['Order', 'Status'])
  assert.deepEqual(segments('varchar(200)'), ['varchar', '(200)'])
  assert.deepEqual(segments('IX_Users_OrganizationId'), ['IX_', 'Users_', 'OrganizationId'])
  assert.deepEqual(subsegments('line12'), ['line', '12'])
  assert.deepEqual(segments('app.kubernetes.io/part-of'), ['app.', 'kubernetes.', 'io/', 'part-', 'of'])
  for (const text of ['ExternalSettlementReferenceIdentifierFromUpstreamClearingHouse', 'member_id, due', 'x', 'enum:OrderStatus']) {
    assert.equal(segments(text).join(''), text)
  }
})

test('wrapping breaks between words before inside them, in balanced lines, and cuts a word longer than a line with an ellipsis', () => {
  assert.deepEqual(wrapText('OrderStatus', 200, mono), ['OrderStatus'])
  assert.deepEqual(wrapText('loan_member_due', 64, mono), ['loan_', 'member_', 'due'])
  // As few lines as filling them takes, as even as the break points allow: never a short piece alone on the last.
  assert.deepEqual(wrapText('loan_member_due', 100, mono), ['loan_', 'member_due'])
  const name = 'index_member_identity_signing_keys_on_account_id'
  assert.deepEqual(wrapText(name, 300, mono), ['index_member_identity_', 'signing_keys_on_account_id'])
  // Between words first: an identifier that fits a line is never broken inside.
  assert.deepEqual(wrapText('(sort_path)\u00a0→ (sort_path, \u2003identifier)', 200, mono), [
    '(sort_path)\u00a0→ ',
    '(sort_path, \u2003identifier)',
  ])
  assert.deepEqual(wrapText('account_id, inbox_id', 100, mono), ['account_id, ', 'inbox_id'])
  // A sign stays with the item it marks, a parenthesized expression too: never alone at a line's end.
  for (const room of [80, 96, 120, 160]) {
    for (const line of wrapText('(id)\u00a0→ (id, \u2003(lower(email)))', room, mono)) {
      assert.ok(!/\u2003$/u.test(line), `${line} at ${room}`)
    }
  }
  assert.deepEqual(wrapText('Supercalifragilistic', 64, mono), ['Superca…'])
  // Never inside a word: a word wider than a line starts its own, cut, and the text ends there.
  const long = 'display_name_representation_id'
  assert.deepEqual(wrapText(long, 112, mono), ['display_name_', 'representatio…'])
  assert.ok(wrapCut(long, wrapText(long, 112, mono)))
  assert.ok(!wrapCut(long, wrapText(long, 128, mono)))
  assert.deepEqual(wrapText(long, 128, mono), ['display_name_', 'representation_', 'id'])
  // A separator wins over a case change: `orderId, productId` breaks after the comma, not inside `productId`.
  assert.deepEqual(wrapText('orderId, productId', 128, mono), ['orderId, ', 'productId'])
  assert.deepEqual(wrapText('shippingAddressId', 96, mono), ['shipping', 'AddressId'])
  for (const room of [24, 40, 64, 100, 300]) {
    const text = 'ExternalSettlementReferenceIdentifier_FromUpstream'
    const lines = wrapText(text, room, mono)
    // Whole, or its start up to a cut word.
    if (wrapCut(text, lines)) assert.ok(text.startsWith(lines.join('').slice(0, -1)) && lines.at(-1).endsWith('…'), `${lines} at ${room}`)
    else assert.equal(lines.join(''), text)
    for (const line of lines) assert.ok(mono(line) <= room || line.length <= 2, `${line} fits ${room}`)
  }
})

test('a card is sized for its header (name, kind label and status cell) and rows on one line; narrower, rows and headers grow', () => {
  const sizer = createTextSizer(
    id => (id === 'enum' ? [{label: 'OrderStatus', kind: 'enum'}] : [{label: 'catalog_loan'}]),
    id =>
      id === 'key'
        ? [{kind: 'key', text: 'member_id, due', name: 'loan_member_due'}]
        : [
            {kind: 'column', name: 'title', type: 'varchar(120)'},
            {kind: 'column', name: 'title', type: 'varchar(200)'},
          ],
    estimateText,
  )
  const need = sizer.cardNeed('enum', ['column'])
  // Wide enough: one-line header and rows.
  assert.equal(sizer.header('enum', need), textMetrics.header)
  assert.equal(sizer.row('column', need), 2 * textMetrics.rowPad + textMetrics.line)
  // The OrderStatus header needs its name, the enum label and the status cell: more than its name alone.
  assert.ok(need > estimateText('name', 'OrderStatus') + estimateText('kind', 'enum'))
  // Narrow: the header wraps with its kind and status under the name; the key row puts its name under its columns.
  assert.ok(sizer.header('enum', 140) > textMetrics.header)
  assert.ok(sizer.row('key', 180) >= 2 * textMetrics.rowPad + 2 * textMetrics.line)
})

test("a card's edge, the host's border width, is counted inside its size: its height adds its bottom edge, its width both", () => {
  const sizer = edge =>
    createTextSizer(
      () => [{label: 'catalog_loan'}],
      () => [{kind: 'column', name: 'title', type: 'varchar(120)'}],
      estimateText,
      {...defaultChrome, edge},
    )
  const model = {tables: ['card'], columns: new Map([['card', ['column']]])}
  const sized = edge => {
    const width = sizer(edge).cardNeed('card', ['column'])
    return {width, height: cardHeight(model, 'card', rowGeometry(model, width, sizer(edge)))}
  }
  const thin = sized(1),
    thick = sized(2)
  assert.equal(thin.height, textMetrics.header + 2 * textMetrics.rowPad + textMetrics.line + 1)
  assert.equal(thick.height, thin.height + 1)
  assert.equal(thick.width, thin.width + 2)
})

test("a single extraction's rows reserve no status glyph cell, nor the gap before it; a comparison's keep both", () => {
  const sizer = chrome =>
    createTextSizer(
      () => [{label: 'id'}],
      () => [{kind: 'column', name: 'organization_id', type: 'character varying(320)'}],
      estimateText,
      chrome,
    )
  const comparison = sizer(defaultChrome).cardNeed('card', ['column'])
  const extraction = sizer(withoutStatus(defaultChrome)).cardNeed('card', ['column'])
  assert.equal(comparison - extraction, defaultChrome.rowGap + defaultChrome.glyph)
  // So a row that fits a single extraction's card on one line would wrap in a comparison's card as wide.
  const line = 2 * textMetrics.rowPad + textMetrics.line
  assert.equal(sizer(withoutStatus(defaultChrome)).row('column', extraction), line)
  assert.ok(sizer(defaultChrome).row('column', extraction) > line)
})

test('a cut word keeps whole characters: a symbol outside the BMP is never split in two', () => {
  assert.deepEqual(wrapText('a😀😀', 24, mono), ['a…'])
  const points = text => [...text].length * 8
  const lines = wrapText('a😀😀😀_b', 32, points)
  assert.deepEqual(lines, ['a😀😀…'])
  for (const line of lines) assert.ok(line.isWellFormed(), line)
})

test('cutting a long word measures only the start it shows, not every shorter start of the rest', () => {
  let measured = 0
  const counting = text => {
    measured += text.length
    return mono(text)
  }
  const lines = wrapText(`${'x'.repeat(10_000)} tail`, 100, counting)
  assert.deepEqual(lines, [`${'x'.repeat(11)}…`])
  // The word and its parts once each, then a dozen short starts: not the ~50 million characters of every prefix.
  assert.ok(measured < 50_000, `${measured} characters measured`)
})

test('a row of one word wider than its line is one line tall, and still draws that word cut, not whole', () => {
  const word = 'supercalifragilisticexpialidocious'
  const sizer = createTextSizer(
    () => [{label: 'catalog'}],
    id => (id === 'value' ? [{kind: 'value', text: word}] : [{kind: 'key', text: word}]),
    estimateText,
  )
  const oneLine = 2 * textMetrics.rowPad + textMetrics.line
  for (const [id, role] of [
    ['value', 'value'],
    ['key', 'key'],
  ]) {
    assert.equal(sizer.row(id, 160), oneLine, id)
    // The view sees a one-line row and asks for its lines as fitting.
    const lines = sizer.lines(role, word, 160, true)
    assert.equal(lines.length, 1, id)
    assert.ok(wrapCut(word, lines) && lines[0].endsWith('…'), `${id}: ${lines}`)
    // A row wide enough still draws the word whole.
    const wide = sizer.cardNeed('catalog', [id])
    assert.deepEqual(sizer.lines(role, word, wide, true), [word], id)
  }
})
