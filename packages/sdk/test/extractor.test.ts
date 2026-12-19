import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import fs from 'node:fs'
import {mkdtemp, rm, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {syncBuiltinESMExports} from 'node:module'
import {join} from 'node:path'
import {mock, test} from 'node:test'
import {runInNewContext} from 'node:vm'
import {basis, basisDigest, canonicalJson, extraction, generations} from '../src/extractor.ts'
import {Context, Pipeline} from '../src/extractor/pipeline.ts'
import {failureSummary} from '../src/extractor/report.ts'
import {writeAll} from '../src/extractor/stdout.ts'

// The same digests the Rust SDK's tests expect (packages/extractors/sdk/tests/generation.rs).
const cart = basis({input: 'class Cart {}', prompt: 'Summarize.', model: 'fake-summarizer@1'})
const CART_DIGEST = 'sha256:02c585f6060308c569e5b1258bb4fa5198e1dc491f9424f3687c5d58b2a8d8d9'

test('a basis hashes its parts and keeps the model verbatim', () => {
  assert.deepEqual(cart, {
    input: 'sha256:b6a57a5700a3228e12314dc29a611932d30a15d9a470859b7fa27d071bb07c8d',
    prompt: 'sha256:af639d92c6b7997ae8f55fee998ce444d8077f9bface7147a210656046b058ab',
    model: 'fake-summarizer@1',
  })
  assert.equal(basisDigest(cart), CART_DIGEST)
  // Key order doesn't matter; non-strings hash as canonical JSON.
  assert.equal(basisDigest({model: cart.model, prompt: cart.prompt, input: cart.input}), CART_DIGEST)
  assert.equal(basis({context: {files: ['a', 'b']}}).context, 'sha256:91ebe95a33b44a953051c279ae1082f32291926c51001f2d3d8db846ef56ba97')
  assert.deepEqual(basis({model: 'm@2'}, {verbatim: []}), {
    model: 'sha256:3af2c7166bce4d6b5bda3829309bfb57442fe71514c2305ea005b8e9d141a379',
  })
})

test('a basis checks its limits', () => {
  assert.throws(() => basis({}), RangeError)
  assert.throws(() => basis(Object.fromEntries(Array.from({length: 17}, (_, n) => [`p${n}`, 'x']))), RangeError)
  assert.throws(() => basis({'9lives': 'x'}), RangeError)
  assert.throws(() => basis({model: 'x'.repeat(257)}), RangeError)
  assert.throws(() => basis({model: 1}), RangeError)
})

test('canonical JSON is RFC 8785', () => {
  assert.equal(
    canonicalJson({b: [1, 2.5, -0, 'é\u2028'], a: null, é: true, z: {y: 1e21}}),
    '{"a":null,"b":[1,2.5,0,"é\u2028"],"z":{"y":1e+21},"é":true}',
  )
})

test('generations reuse a stored value by declared path and basis', async () => {
  const directory = await mkdtemp(join(tmpdir(), 'projections-generations-'))
  try {
    const file = join(directory, 'generations.jsonl')
    await writeFile(
      file,
      [
        JSON.stringify({path: '/data/summary', basis: CART_DIGEST, value: 'Holds a cart.'}),
        'not json',
        JSON.stringify({path: '/data/title', basis: CART_DIGEST, value: {short: 'Cart'}}),
        '',
      ].join('\n'),
    )
    const store = await generations({generations: {file}})
    assert.equal(store.size, 2)
    assert.equal(store.get('/data/summary', cart), 'Holds a cart.')
    assert.deepEqual(store.get('/data/title', cart), {short: 'Cart'})
    // Another path with the same basis is another value.
    assert.equal(store.get('/data/other', cart), undefined)
    let calls = 0
    const produce = () => {
      calls += 1
      return 'Fresh.'
    }
    assert.equal(await store.generate('/data/summary', cart, produce), 'Holds a cart.')
    assert.equal(await store.generate('/data/summary', basis({input: 'class Bag {}'}), produce), 'Fresh.')
    assert.equal(calls, 1)
  } finally {
    await rm(directory, {recursive: true, force: true})
  }
})

test('without a snapshot, or with an unreadable one, every value is generated', async () => {
  for (const request of [{}, {generations: {file: join(tmpdir(), 'projections-missing-generations.jsonl')}}]) {
    const store = await generations(request)
    assert.equal(store.size, 0)
    assert.equal(await store.generate('/data/summary', cart, () => Promise.resolve('New.')), 'New.')
  }
})

test('an extraction fills in the protocol and sorts its items by ID, as the Engine does', () => {
  const document = extraction({
    entities: {'team:b': {kind: 'team', label: 'B'}, 'team:a': {id: 'team:a', kind: 'team', label: 'A'}},
    relationships: new Map([['owns', {kind: 'owns', from: 'team:a', to: 'team:b'}]]),
    metadata: {authority: 'declared'},
  })
  assert.deepEqual(document, {
    protocolVersion: 0,
    schema: 'graph/v0',
    entities: [
      {id: 'team:a', kind: 'team', label: 'A'},
      {id: 'team:b', kind: 'team', label: 'B'},
    ],
    relationships: [{id: 'owns', kind: 'owns', from: 'team:a', to: 'team:b'}],
    metadata: {authority: 'declared'},
  })
  // U+FF5E sorts after U+1F600 by code point, before it by UTF-16 code unit.
  const ids = ['\u{1F600}', '\uFF5E', 'a']
  const sorted = extraction({schema: 'architecture/v0', entities: ids.map(id => ({id, kind: 'k', label: id}))})
  assert.equal(sorted.schema, 'architecture/v0')
  assert.deepEqual(
    sorted.entities.map(entity => entity.id),
    ['a', '\u{1F600}', '\uFF5E'],
  )
  // An extraction it built is fields it takes as they are, so an extractor can return one for result() to write.
  assert.deepEqual(extraction(document), document)
})

test('an extraction explains what is wrong with its items', () => {
  const entity = {id: 'a', kind: 'k', label: 'A'}
  const cases: [() => unknown, RegExp][] = [
    [() => extraction({entities: 'a' as never}), /array of objects/u],
    [() => extraction({entities: [['a']] as never}), /entities\[0\] is an array, not an object/u],
    [() => extraction({entities: [{kind: 'k'}] as never}), /entities\[0\] has no id/u],
    [() => extraction({entities: {a: {id: 'b', kind: 'k', label: 'A'}}}), /has the id "b"/u],
    [() => extraction({entities: [{id: 'a', kind: 'k'}] as never}), /entity "a" needs label/u],
    [() => extraction({relationships: [{id: 'r', kind: 'k', from: 'a'}] as never}), /relationship "r" needs to/u],
    [() => extraction({entities: [entity], relationships: [{...entity, from: 'a', to: 'a'}]}), /Two items/u],
    [() => extraction({schema: 'graph' as never}), /domain schema/u],
    [() => void Reflect.apply(extraction, undefined, [{colour: 'red'}]), /no field "colour"/u],
    [() => void Reflect.apply(extraction, undefined, [{protocolVersion: 1}]), /no field "protocolVersion"/u],
  ]
  for (const [call, message] of cases) assert.throws(call, message)
})

// A module specifier: a file URL, which a Windows path (D:\...) is not.
const sdk = new URL('../src/extractor.ts', import.meta.url).href
const run = (script: string) =>
  execFileSync(process.execPath, ['--input-type=module', '-e', `import {result} from ${JSON.stringify(sdk)}\n${script}`], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  })

test('result writes one extraction to stdout, once', () => {
  const written = run(`result({entities: [{id: 'a', kind: 'k', label: 'é', data: {n: 1}}]})`)
  assert.deepEqual(JSON.parse(written), {
    protocolVersion: 0,
    schema: 'graph/v0',
    entities: [{id: 'a', kind: 'k', label: 'é', data: {n: 1}}],
    relationships: [],
  })
  assert.throws(() => run(`result(); result()`), /call it once/u)
})

test('result names the item whose value JSON cannot hold', () => {
  for (const value of ['Number.NaN', '1n']) {
    assert.throws(
      () => run(`result({entities: [{id: 'a', kind: 'k', label: 'A'}, {id: 'b', kind: 'k', label: 'B', data: {v: ${value}}}]})`),
      (error: {stdout: string; stderr: string}) =>
        error.stderr.includes(`The item "b" holds a value JSON can't represent`) && error.stdout === '',
    )
  }
})

test('a thrown value JSON has no text for has the shared summary', () => {
  assert.equal(failureSummary({toJSON: () => undefined}), 'The extractor failed')
  // A cause that can't be asked about could be anything, a failed child process too: only the shared words are safe.
  const revoked = Proxy.revocable({}, {})
  revoked.revoke()
  assert.equal(failureSummary(new Error('outer', {cause: revoked.proxy})), 'The extractor failed')
  const unsayable = Object.assign(() => undefined, {
    toString: () => {
      throw new Error('no text')
    },
  })
  assert.equal(failureSummary(new Error('outer', {cause: unsayable})), 'outer')
  assert.equal(failureSummary(revoked.proxy), 'The extractor failed')
  // A function's own toString() can return anything: its text is what that converts to.
  assert.equal(failureSummary(Object.assign(() => undefined, {toString: () => 42})), '42')
  assert.equal(failureSummary(Object.assign(Object.create(null), {reason: 'gone'})), '{"reason":"gone"}')
})

test('an uncaught error after result leaves the whole extraction on stdout', () => {
  const report = new URL('../src/extractor/report.ts', import.meta.url).href
  const script = [
    `import {reportFailures} from ${JSON.stringify(report)}`,
    `reportFailures()`,
    `result({entities: Array.from({length: 20000}, (_, i) => ({id: \`e\${i}\`, kind: 'k', label: 'x'.repeat(100)}))})`,
    `setTimeout(() => { throw new Error('after the extraction') })`,
  ].join('\n')
  assert.throws(
    () =>
      execFileSync(process.execPath, ['--input-type=module', '-e', `import {result} from ${JSON.stringify(sdk)}\n${script}`], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
        maxBuffer: 64 * 1024 * 1024,
      }),
    (error: {status: number; stdout: string; stderr: string}) => {
      const written: unknown = JSON.parse(error.stdout)
      const entities = typeof written === 'object' && written !== null && 'entities' in written ? written.entities : undefined
      return error.status === 1 && Array.isArray(entities) && entities.length === 20000 && error.stderr.includes('after the extraction')
    },
  )
})

test('an error from another realm says its message, and a long summary keeps whole words within a thousand characters', () => {
  const foreign: unknown = runInNewContext("new Error('from a vm', {cause: new Error('its cause')})")
  assert.equal(failureSummary(foreign), 'from a vm: its cause')
  assert.equal(failureSummary(new Error('ééé '.repeat(300_000))), `${'ééé '.repeat(250).trimEnd()}…`)
  const cut = `${'a'.repeat(980)} https://user:${'t'.repeat(100)}@example.test`
  assert.equal(failureSummary(new Error(cut)), `${'a'.repeat(980)}…`)
  // U+FEFF isn't whitespace to the runner's redaction: no cut keeps a password without its host.
  const separated = `${'a'.repeat(980)} https://user:ttt\uFEFF${'t'.repeat(100)}@example.test`
  assert.equal(failureSummary(new Error(separated)), `${'a'.repeat(980)}…`)
})

test('a failure report whose summary has a lone surrogate is still one the runner reads', () => {
  const report = new URL('../src/extractor/report.ts', import.meta.url).href
  const script = [
    `import {reportFailures} from ${JSON.stringify(report)}`,
    `reportFailures()`,
    `setTimeout(() => { throw new Error('schema \\ud800 missing') })`,
  ].join('\n')
  assert.throws(
    () => execFileSync(process.execPath, ['--input-type=module', '-e', script], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']}),
    (error: {stdout: string}) => error.stdout.includes('"summary":"schema \uFFFD missing"') && !error.stdout.includes('\\ud800'),
  )
})

test('an uncaught error shows its causes in the log', () => {
  const report = new URL('../src/extractor/report.ts', import.meta.url).href
  const script = [
    `import {reportFailures} from ${JSON.stringify(report)}`,
    `reportFailures()`,
    `setTimeout(() => { throw new Error('outer', {cause: new Error('the inner detail')}) })`,
  ].join('\n')
  assert.throws(
    () => execFileSync(process.execPath, ['--input-type=module', '-e', script], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']}),
    (error: {stderr: string}) => error.stderr.includes('[cause]') && error.stderr.includes('the inner detail'),
  )
})

test('an uncaught error is logged whole, however deep its causes and long its strings and arrays', () => {
  const report = new URL('../src/extractor/report.ts', import.meta.url).href
  const script = [
    `import {reportFailures} from ${JSON.stringify(report)}`,
    `reportFailures()`,
    `let cause = new Error('the root diagnosis')`,
    `for (let depth = 0; depth < 6; depth++) cause = new Error('context ' + depth, {cause})`,
    // A URL across inspect()'s default 10,000-character cut, in a thrown string.
    `const url = 'x'.repeat(9990) + ' https://user:secret@example.test'`,
    // A diagnosis past inspect()'s default 100 array items.
    `const items = Array.from({length: 150}, (_, index) => (index === 140 ? 'the item diagnosis' : 'item'))`,
    `setTimeout(() => { throw new Error('outer', {cause: [cause, url, items]}) })`,
  ].join('\n')
  assert.throws(
    () => execFileSync(process.execPath, ['--input-type=module', '-e', script], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']}),
    (error: {stderr: string}) =>
      error.stderr.includes('the root diagnosis') &&
      error.stderr.includes('secret@example.test') &&
      error.stderr.includes('the item diagnosis'),
  )
})

test('a failed child process held in an array is still found', () => {
  let failed: unknown
  let said = ''
  try {
    execFileSync(process.execPath, ['-e', "console.error('Authorization: Bearer s3cr3t-held'); process.exit(3)"], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
    })
  } catch (error) {
    failed = error
    said = error instanceof Error && 'stderr' in error ? String(error.stderr) : ''
  }
  assert.ok(said.includes('s3cr3t-held'))
  for (const thrown of [[failed], new AggregateError([[failed]], said), new Error(said, {cause: [[failed]]})]) {
    assert.equal(failureSummary(thrown), 'A command exited with exit code 3')
  }
})

test("Node's refusal of a value it was given never repeats the value", () => {
  let refused: unknown
  try {
    execFileSync(process.execPath, ['--token=s3cr3t-refused\0'])
  } catch (error) {
    refused = error
  }
  assert.equal(
    failureSummary(new Error(`Cannot fetch: ${String(refused)}`, {cause: refused})),
    'Node refused a value it was given (ERR_INVALID_ARG_VALUE)',
  )
})

test('an error whose message is not a string has the shared summary', () => {
  const error = new Error('replaced')
  Object.defineProperty(error, 'message', {value: null})
  assert.equal(failureSummary(error), 'The extractor failed')
})

test('a failure report is the only document even when an exit listener throws', () => {
  const script = [
    `import {fail} from ${JSON.stringify(sdk)}`,
    `import {reportFailures} from ${JSON.stringify(new URL('../src/extractor/report.ts', import.meta.url).href)}`,
    `reportFailures()`,
    `process.on('exit', () => { throw new Error('the listener failed') })`,
    `fail('The schema has no tables')`,
  ].join('\n')
  assert.throws(
    () => execFileSync(process.execPath, ['--input-type=module', '-e', script], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']}),
    (error: {stdout: string}) => {
      const written: unknown = JSON.parse(error.stdout)
      return typeof written === 'object' && written !== null && 'failure' in written
    },
  )
})

test('a fail() in another error listener writes no second document, and a thrown value that is no Error is in the log', () => {
  const script = [
    `import {fail} from ${JSON.stringify(sdk)}`,
    `import {reportFailures} from ${JSON.stringify(new URL('../src/extractor/report.ts', import.meta.url).href)}`,
    `reportFailures()`,
    `process.on('uncaughtException', () => fail('The listener failed too'))`,
    `const thrown = {code: 'E_SCHEMA'}; thrown.self = thrown`,
    `setTimeout(() => { throw thrown })`,
  ].join('\n')
  assert.throws(
    () => execFileSync(process.execPath, ['--input-type=module', '-e', script], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']}),
    (error: {stdout: string; stderr: string}) => {
      const written: unknown = JSON.parse(error.stdout)
      const failure = typeof written === 'object' && written !== null && 'failure' in written ? written.failure : undefined
      return JSON.stringify(failure) === '{"summary":"The extractor failed"}' && error.stderr.includes('E_SCHEMA')
    },
  )
})

test('fail() after result() leaves the whole extraction on stdout', () => {
  const script = [
    `import {fail} from ${JSON.stringify(sdk)}`,
    `result({entities: Array.from({length: 20000}, (_, i) => ({id: \`e\${i}\`, kind: 'k', label: 'x'.repeat(100)}))})`,
    `fail('After the extraction')`,
  ].join('\n')
  assert.throws(
    () =>
      execFileSync(process.execPath, ['--input-type=module', '-e', `import {result} from ${JSON.stringify(sdk)}\n${script}`], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
        maxBuffer: 64 * 1024 * 1024,
      }),
    (error: {status: number; stdout: string}) => {
      const written: unknown = JSON.parse(error.stdout)
      const entities = typeof written === 'object' && written !== null && 'entities' in written ? written.entities : undefined
      return error.status === 1 && Array.isArray(entities) && entities.length === 20000
    },
  )
})

test('an error whose message or cause getter throws still has a summary', () => {
  const guarded = new Error('The schema has no tables')
  Object.defineProperty(guarded, 'cause', {
    get() {
      throw new Error('no cause')
    },
  })
  // A cause that can't be read could hide a failed child process: only the shared words are safe.
  assert.equal(failureSummary(guarded), 'The extractor failed')
  const silent = new Error('replaced')
  Object.defineProperty(silent, 'message', {
    get() {
      throw new Error('no message')
    },
  })
  assert.equal(failureSummary(silent), 'The extractor failed')
})

test('a write to a full pipe waits for its reader rather than spinning', () => {
  const full = Object.assign(new Error('EAGAIN: resource temporarily unavailable, write'), {code: 'EAGAIN'})
  let attempts = 0
  const written: string[] = []
  const writeSync = mock.method(fs, 'writeSync', (_fd: number, bytes: Buffer, offset: number) => {
    attempts++
    if (attempts <= 2) throw full
    written.push(bytes.subarray(offset).toString('utf8'))
    return bytes.length - offset
  })
  syncBuiltinESMExports()
  try {
    const started = performance.now()
    writeAll(1, 'the report')
    // Two full pipes: it waited 1 ms, then 2 ms.
    assert.ok(performance.now() - started >= 3, 'it waited between attempts')
    assert.deepEqual(written, ['the report'])
  } finally {
    writeSync.mock.restore()
    syncBuiltinESMExports()
  }
})

test("a child process's failure says how it ended, not what it was given or wrote", () => {
  // Its command line and output can hold a token; the summary is shared beyond the run's log.
  let thrown: unknown
  try {
    execFileSync(process.execPath, ['-e', 'console.error("Authorization: Bearer s3cr3t"); process.exit(3)'], {stdio: 'pipe'})
  } catch (error) {
    thrown = error
  }
  assert.equal(failureSummary(thrown), 'A command exited with exit code 3')
  // Any other message could repeat what it was given or wrote: an error holding it says only the SDK's words.
  assert.equal(failureSummary(new Error('Cannot read the schema', {cause: thrown})), 'A command exited with exit code 3')
})

test('an error that is its own cause keeps its message', () => {
  const looped = new Error('The schema has no tables')
  looped.cause = looped
  assert.equal(failureSummary(looped), 'The schema has no tables')
  const first = new Error('Cannot read the schema')
  const second = new Error('Cannot read the schema', {cause: first})
  first.cause = second
  assert.equal(failureSummary(first), 'Cannot read the schema')
})

/** What a failed child process wrote to stderr, as its error holds it. */
const stderrOf = (failed: unknown): string => {
  const written: unknown = typeof failed === 'object' && failed !== null ? Reflect.get(failed, 'stderr') : undefined
  return String(written).trim()
}

test("a stage's failure says only which stage failed, whatever its message says since", async () => {
  let thrown: unknown
  try {
    execFileSync(process.execPath, ['-e', 'console.error("Authorization: Bearer s3cr3t"); process.exit(3)'], {stdio: 'pipe'})
  } catch (error) {
    thrown = error
  }
  const failed = await new Pipeline([
    {
      name: 'example/fetch',
      run: () => {
        throw thrown
      },
    },
  ])
    .run(new Context([], []))
    .then(
      () => undefined,
      (error: unknown) => error,
    )
  assert.ok(failed instanceof Error)
  failed.message += `: ${stderrOf(thrown)}`
  assert.equal(failureSummary(failed), 'Stage "example/fetch" failed: A command exited with exit code 3')
  // Another copy of the SDK (an installed library's, beside the CLI's embedded one) knows its words too.
  const copy: unknown = await import(`${new URL('../src/extractor/stage-failure.ts', import.meta.url).href}?copy`)
  const make: unknown = typeof copy === 'object' && copy !== null ? Reflect.get(copy, 'stageFailure') : undefined
  assert.ok(typeof make === 'function')
  const elsewhere: unknown = Reflect.apply(make, undefined, ['example/fetch', thrown])
  assert.ok(elsewhere instanceof Error)
  elsewhere.message += `: ${stderrOf(thrown)}`
  assert.equal(failureSummary(elsewhere), 'Stage "example/fetch" failed: A command exited with exit code 3')
})

test('a failed child process whose details or holder cannot be read still keeps what it wrote out', () => {
  let thrown: unknown
  try {
    execFileSync(process.execPath, ['-e', 'console.error("Authorization: Bearer s3cr3t"); process.exit(3)'], {stdio: 'pipe'})
  } catch (error) {
    thrown = error
  }
  assert.ok(thrown instanceof Error)
  const said = stderrOf(thrown)
  Object.defineProperty(thrown, 'spawnargs', {
    get() {
      throw new Error('unreadable')
    },
  })
  assert.equal(failureSummary(new Error(`Cannot fetch: ${said}`, {cause: thrown})), 'A command exited with exit code 3')
  const hiding = new AggregateError([], `Cannot fetch: ${said}`, {cause: thrown})
  Object.defineProperty(hiding, 'errors', {
    get() {
      throw new Error('unreadable')
    },
  })
  // Its own words are left out, whatever its errors hold; its readable cause names the process.
  assert.equal(failureSummary(hiding), 'A command exited with exit code 3')
  // A spawn's error holds its arguments in spawnargs, never named as the program.
  const spawned = Object.assign(new Error('spawn ENOENT'), {code: 'ENOENT', spawnargs: ['--token=s3cr3t']})
  assert.equal(failureSummary(spawned), 'A command failed')
  // A shape that can't be asked about, as a revoked proxy can't, is taken for a failed child process.
  const revoked = Proxy.revocable([], {})
  revoked.revoke()
  const unasked = Object.assign(new Error(`Command failed: git --token=s3cr3t\n${said}`), {output: revoked.proxy, pid: 1, status: 2})
  assert.equal(failureSummary(unasked), 'A command exited with exit code 2')
  // A cause can be an array of errors.
  assert.equal(failureSummary(new Error(`Cannot fetch: ${said}`, {cause: [thrown]})), 'A command exited with exit code 3')
  // Errors that can't be read could hold one: its own words are left out.
  const unread = new AggregateError([], `Cannot fetch: ${said}`)
  Object.defineProperty(unread, 'errors', {
    get() {
      throw new Error('unreadable')
    },
  })
  assert.equal(failureSummary(unread), 'The extractor failed')
  // An endless iterator is read only as far as the bound.
  const endless = new AggregateError([], `Cannot fetch: ${said}`)
  Object.defineProperty(endless.errors, Symbol.iterator, {
    *value() {
      for (;;) yield new Error('padding')
    },
  })
  assert.equal(failureSummary(endless), 'The extractor failed')
  const many = new AggregateError(
    Array.from({length: 500_000}, () => new Error('padding')),
    `Cannot fetch: ${said}`,
  )
  assert.equal(failureSummary(many), 'The extractor failed')
})

test('a command line is never parsed for its program', () => {
  // Node's error can't say whether a shell ran the command, so no part of it is named (.decisions/0031).
  const executed = (cmd: string) => Object.assign(new Error(`Command failed: ${cmd}`), {cmd, code: 1, killed: false, signal: null})
  for (const commandLine of ['git fetch', 'AUTH_TOKEN=s3cr3t git fetch', "PASSWORD='first s3cr3t last' false"]) {
    assert.equal(failureSummary(executed(commandLine)), 'A command exited with exit code 1')
  }
  // `execSync`'s error: its command line only in its message.
  const ran = Object.assign(new Error('Command failed: git fetch --token=s3cr3t\nsome output'), {
    output: [null, '', ''],
    pid: 1,
    status: 2,
    signal: null,
  })
  assert.equal(failureSummary(ran), 'A command exited with exit code 2')
})
