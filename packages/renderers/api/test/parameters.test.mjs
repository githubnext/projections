import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {plain} from '../../kit/test/markup.mjs'
import {writtenParameters} from '../node_modules/.cache/test/parameters.js'
import {Segments} from '../node_modules/.cache/test/runs.js'
import {contractSignatures} from '../node_modules/.cache/test/signature-contracts.js'
import {signatureLayout, signatureSegments, signatureTokens} from '../node_modules/.cache/test/signature.js'

/** A parameter as api/v0 records it. */
const parameter = (name, type = 'T', extra = {}) => ({
  name,
  type: {text: type},
  optional: false,
  variadic: false,
  passing: 'value',
  ...extra,
})
/** A signature of parameters named (each `name` or `[name, type]`). */
const signature = (...parameters) => ({
  parameters: parameters.map(item => (Array.isArray(item) ? parameter(...item) : parameter(item))),
  returns: {text: 'void'},
})
/** Each parameter's written text, in written order, or nothing when they can't be found. */
const written = (text, ...names) => writtenParameters(text, signature(...names))?.parameters.map(item => text.slice(item.start, item.end))

/** Each side's text from the merged runs, and the merged line as drawn: After's text with Before's removals in place. */
function texts(segments) {
  const side = name =>
    signatureTokens(segments, name)
      .map(token => token.text)
      .join('')
  return {before: side('before'), after: side('after')}
}
/** The runs a merged line marks, as `+text`, `-text` or `~text` (moved), in order; quiet separators are unmarked. */
const marks = segments =>
  segments
    .filter(segment => segment.kind !== 'same' && !segment.quiet && !(segment.kind === 'moved' && segment.side === 'before'))
    .map(segment => `${{added: '+', removed: '-', moved: '~'}[segment.kind]}${segment.text}`)

/** Two signatures merged with contracts of one overload each, checked to rebuild both texts. */
function merged(before, beforeNames, after, afterNames) {
  const segments = signatureSegments(before, after, {before: [signature(...beforeNames)], after: [signature(...afterNames)]})
  assert.deepEqual(texts(segments), {before, after})
  return segments
}

test('parameters are found where each language writes them', () => {
  // TypeScript, a nested generic and a default holding commas.
  assert.deepEqual(written('f<K, V>(map: Map<K, V>, options: Options = {a: 1, b: [2, 3]}): void', 'map', 'options'), [
    'map: Map<K, V>',
    'options: Options = {a: 1, b: [2, 3]}',
  ])
  // A destructured parameter's synthetic name names no piece: it takes the one left.
  assert.deepEqual(written('f({a, b}: Options, c: number): void', '__0', 'c'), ['{a, b}: Options', 'c: number'])
  // An arrow's parameter list is no parameter list of the signature's.
  assert.deepEqual(written('on(listener: (event: Event, detail: string) => void): this', 'listener'), [
    'listener: (event: Event, detail: string) => void',
  ])
  // Python: `self` is left out of the contract, and `/` and `*` are markers, not parameters.
  assert.deepEqual(written("def __init__(self, name: str, /, *, strict: bool = False, sep: str = ', ') -> None", 'name', 'strict', 'sep'), [
    'name: str',
    'strict: bool = False',
    "sep: str = ', '",
  ])
  // PHP: a promoted property and a default that is a comma.
  assert.deepEqual(written("public function __construct(private string $separator = ',', ?int $limit = null)", 'separator', 'limit'), [
    "private string $separator = ','",
    '?int $limit = null',
  ])
  // Rust: lifetimes open no string, and `&self` is the parameter `self`.
  assert.deepEqual(
    written("pub fn parse<'a>(&'a self, input: &'a str, map: HashMap<&'a str, u32>) -> Result<(), E>", 'self', 'input', 'map'),
    ["&'a self", "input: &'a str", "map: HashMap<&'a str, u32>"],
  )
  // .NET: the name after its type, a namespace-qualified generic return before it.
  assert.deepEqual(
    written(
      'public System.Threading.Tasks.Task<Receipt> Client.PayAsync(System.Decimal amount, System.String currency = "U, S") ',
      'amount',
      'currency',
    ),
    ['System.Decimal amount', 'System.String currency = "U, S"'],
  )
  // Swift: an argument label before the name.
  assert.deepEqual(written('func move(from source: Int, to destination: Int) -> Bool', 'source', 'destination'), [
    'from source: Int',
    'to destination: Int',
  ])
  // GraphQL sorts its arguments by name: they are still found in written order.
  assert.deepEqual(written('products(first: Int = 20, after: String): ProductConnection!', 'after', 'first'), [
    'first: Int = 20',
    'after: String',
  ])
  // A single-quoted literal type holding a comma is one parameter; a lifetime in a generic opens no string.
  assert.deepEqual(written("f(value: 'a,b', other: T): void", 'value', 'other'), ["value: 'a,b'", 'other: T'])
  assert.deepEqual(written("fn f<T: 'static>(x: &'a T, y: u8)", 'x', 'y'), ["x: &'a T", 'y: u8'])
  // No parameters: the first empty list.
  assert.deepEqual(written('now(): () => Date'), [])
  // A parameter the text doesn't name, or more parameters than pieces: not found.
  assert.equal(written('f(a: A): void', 'a', 'b'), undefined)
  assert.equal(written('f(a: A, b: B): void', 'a', 'c'), undefined)
})

test("a parameter appended after the others marks it, not the comma before it (the owner's case)", () => {
  const before = 'charge(cardToken: string, amountCents: number): Promise<string>',
    after = 'charge(cardToken: string, amountCents: number, signal?: AbortSignal): Promise<string>'
  const segments = merged(before, ['cardToken', 'amountCents'], after, ['cardToken', 'amountCents', 'signal'])
  assert.deepEqual(segments, [
    {text: 'charge(cardToken: string, amountCents: number', kind: 'same'},
    {text: ', ', kind: 'added', quiet: true},
    {text: 'signal?: AbortSignal', kind: 'added'},
    {text: '): Promise<string>', kind: 'same'},
  ])
  assert.equal(signatureLayout(segments), 'inline')
  const markup = renderToStaticMarkup(createElement(Segments, {segments}))
  assert.deepEqual(
    [...markup.matchAll(/<ins[^>]*>(.*?)<\/ins>/gu)].map(([, run]) => plain(run)),
    ['signal?: AbortSignal'],
  )
  // Without a contract the token diff keeps the same rule.
  assert.deepEqual(signatureSegments(before, after), segments)
})

test('a removed parameter is struck whole, its separator plain, wherever it was', () => {
  const was = 'refund(chargeId: string, amountCents: number, reason: string): Promise<void>'
  assert.deepEqual(
    marks(
      merged(was, ['chargeId', 'amountCents', 'reason'], 'refund(chargeId: string, reason: string): Promise<void>', ['chargeId', 'reason']),
    ),
    ['-amountCents: number'],
  )
  assert.deepEqual(
    marks(
      merged(was, ['chargeId', 'amountCents', 'reason'], 'refund(amountCents: number, reason: string): Promise<void>', [
        'amountCents',
        'reason',
      ]),
    ),
    ['-chargeId: string'],
  )
  const last = merged(was, ['chargeId', 'amountCents', 'reason'], 'refund(chargeId: string, amountCents: number): Promise<void>', [
    'chargeId',
    'amountCents',
  ])
  assert.deepEqual(marks(last), ['-reason: string'])
  // The comma before the last one is quiet, so the merged line reads `…number, ~~reason: string~~)`.
  assert.ok(last.some(segment => segment.text === ', ' && segment.kind === 'removed' && segment.quiet))
})

test('a changed parameter marks only what changed in it', () => {
  assert.deepEqual(
    marks(
      merged(
        'pub fn retry(&self, attempts: u32, backoff: Duration) -> Result<(), Error>',
        ['self', ['attempts', 'u32'], 'backoff'],
        'pub fn retry(&self, attempts: u8, backoff: Duration) -> Result<(), Error>',
        ['self', ['attempts', 'u8'], 'backoff'],
      ),
    ),
    ['-u32', '+u8'],
  )
  // A default holding commas gains an item: the item is marked, not the comma before it.
  assert.deepEqual(
    marks(
      merged(
        "def export_rows(rows: list[Row], *, columns: tuple[str, ...] = ('id', 'amount')) -> str",
        ['rows', 'columns'],
        "def export_rows(rows: list[Row], *, columns: tuple[str, ...] = ('id', 'amount', 'memo')) -> str",
        ['rows', 'columns'],
      ),
    ),
    ["+'memo'"],
  )
  // Renamed in place (same position and type): the name is marked.
  assert.deepEqual(marks(merged('f(a: A, b: B): void', ['a', ['b', 'B']], 'f(a: A, c: B): void', ['a', ['c', 'B']])), ['-b', '+c'])
  // A parameter appended after a default that is a comma: the default's comma is the default, the separator quiet.
  assert.deepEqual(
    marks(
      merged(
        "public function __construct(private string $separator = ',')",
        ['separator'],
        "public function __construct(private string $separator = ',', private bool $header = true)",
        ['separator', 'header'],
      ),
    ),
    ['+private bool $header = true'],
  )
})

test('a reordered parameter reads as moved, not removed and added', () => {
  const before = 'transfer(from: Account, to: Account, amountCents: number): Promise<Receipt>',
    after = 'transfer(amountCents: number, from: Account, to: Account): Promise<Receipt>'
  const segments = merged(before, ['from', 'to', 'amountCents'], after, ['amountCents', 'from', 'to'])
  assert.deepEqual(marks(segments), ['~amountCents: number'])
  // Nothing reads as removed or added: what isn't the same is the move or a quiet separator.
  assert.ok(segments.every(segment => segment.kind === 'same' || segment.kind === 'moved' || segment.quiet))
  // Each pane marks it at its own place; the merged line draws After's text.
  for (const side of ['before', 'after']) {
    assert.deepEqual(
      signatureTokens(segments, side).filter(token => token.changed),
      [{text: 'amountCents: number', changed: true, moved: true}],
    )
  }
  const markup = renderToStaticMarkup(createElement(Segments, {segments}))
  assert.equal(plain(markup).replaceAll('&lt;', '<').replaceAll('&gt;', '>'), after)
  assert.match(markup, /<mark class="api-moved" data-change-hue="moved">/u)
  assert.equal(signatureLayout(segments), 'inline')
  // Swapped: one of the two moved.
  const swapped = merged('f(a: A, b: B): void', ['a', 'b'], 'f(b: B, a: A): void', ['b', 'a'])
  assert.equal(marks(swapped).length, 1)
  assert.match(marks(swapped)[0], /^~/u)
})

test('overloads are merged parameter by parameter when each has its contract', () => {
  const before = 'def post(self, entry: Entry) -> None\ndef post(self, amount: Amount) -> None',
    after = 'def post(self, entry: Entry) -> None\ndef post(self, amount: Amount, memo: str = ...) -> None'
  const segments = signatureSegments(before, after, {
    before: [signature('entry'), signature('amount')],
    after: [signature('entry'), signature('amount', 'memo')],
  })
  assert.deepEqual(texts(segments), {before, after})
  assert.deepEqual(marks(segments), ['+memo: str = ...'])
  // A separator between two overloads both keep that changes only its text keeps its mark, or the change wouldn't show.
  assert.deepEqual(marks(signatureSegments('f(); g()', 'f()\ng()')), ['-; ', '+\n'])
  // A contract with another count of signatures than the text has overloads is not used.
  assert.deepEqual(marks(signatureSegments(before, after, {before: [signature('entry')], after: [signature('entry')]})), [
    '+memo: str = ...',
  ])
})

test('where the parameters cannot be found, the token diff still never marks a separator alone', () => {
  // A type's members: `; ` beside an added member is quiet.
  const segments = signatureSegments('interface A { a: string; b: number }', 'interface A { a: string; c: boolean; b: number }')
  assert.deepEqual(marks(segments), ['+c: boolean'])
  // A change that is only a separator keeps its mark, or it would not show.
  assert.deepEqual(marks(signatureSegments('{ a: A, b: B }', '{ a: A; b: B }')), ['-,', '+;'])
})

test("a declaration's contract signatures are read from its data", () => {
  const fixture = JSON.parse(readFileSync(new URL('../fixtures/parameters-after.json', import.meta.url), 'utf8'))
  const charge = fixture.entities.find(entity => entity.id === 'ts:charge')
  assert.deepEqual(
    contractSignatures(charge)?.[0]?.parameters.map(item => item.name),
    ['cardToken', 'amountCents', 'signal'],
  )
  assert.equal(contractSignatures({id: 'x', kind: 'function', label: 'x', data: {signature: 'x()'}}), undefined)
})

test("a union's or a directive's new member is marked, never the `|` beside it", () => {
  assert.deepEqual(marks(signatureSegments('union SearchResult = Product | Category', 'union SearchResult = Product | Category | Brand')), [
    '+Brand',
  ])
  assert.deepEqual(
    marks(
      signatureSegments(
        '@auth(requires: Role = CUSTOMER) on OBJECT | FIELD_DEFINITION',
        '@auth(requires: Role = CUSTOMER) on OBJECT | INTERFACE | FIELD_DEFINITION',
        {before: [signature('requires')], after: [signature('requires')]},
      ),
    ),
    ['+INTERFACE'],
  )
})

test('a GraphQL argument renamed and retyped reads as one removed and one added, in written order', () => {
  const segments = merged(
    'products(first: Int = 20, after: String, category: String): ProductConnection!',
    [
      ['after', 'String'],
      ['category', 'String'],
      ['first', 'Int'],
    ],
    'products(first: Int = 25, after: String, categoryId: ID): ProductConnection!',
    [
      ['after', 'String'],
      ['categoryId', 'ID'],
      ['first', 'Int'],
    ],
  )
  assert.deepEqual(marks(segments), ['-20', '+25', '-category: String', '+categoryId: ID'])
})

test('a run of changes split only by quiet separators still counts once for the layout', () => {
  // `→ Plug, header: "x"` added after a short signature: one added run, so it stays inline.
  const segments = signatureSegments(':accepts, ["json"]', ':accepts, ["json"] → StorefrontWeb.Plugs.ApiKey, header: "x-api-key"')
  assert.ok(segments.some(segment => segment.quiet))
  assert.equal(signatureLayout(segments), 'inline')
})

test('a parameter both moved and changed is removed and added, so neither version is hidden', () => {
  assert.deepEqual(marks(merged('f(a: A, b: B, c: C): void', ['a', 'b', 'c'], 'f(c: D, a: A, b: B): void', ['c', 'a', 'b'])), [
    '+c: D',
    '-c: C',
  ])
})

test("a receiver the contract leaves out doesn't make the separator after it a change", () => {
  assert.deepEqual(marks(merged('def close(self) -> None', [], 'def close(self, timeout: int) -> None', ['timeout'])), ['+timeout: int'])
  assert.deepEqual(marks(merged('def close(self, timeout: int) -> None', ['timeout'], 'def close(self) -> None', [])), ['-timeout: int'])
})

test('punctuation inside a single-quoted value is value, not a separator', () => {
  assert.deepEqual(marks(signatureSegments("def f(sep: str = 'a,b') -> None", "def f(sep: str = 'c;d') -> None")), ['-a,b', '+c;d'])
})

test('a keyword-only marker lost with a move still shows as removed', () => {
  const segments = merged('def f(a: A, b: B, *, c: C) -> None', ['a', 'b', 'c'], 'def f(c: C, a: A, b: B) -> None', ['c', 'a', 'b'])
  assert.deepEqual(marks(segments), ['~c: C', '-*'])
  // The merged line reads `f(c: C, a: A, b: B, ~~*~~)`.
  const markup = renderToStaticMarkup(createElement(Segments, {segments}))
  assert.equal(plain(markup), 'def f(c: C, a: A, b: B, *) -&gt; None')
})
