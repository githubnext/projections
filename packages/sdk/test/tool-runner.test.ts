import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {mkdtempSync, rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {after, test} from 'node:test'
import type {Definition} from '@githubnext/projections-schemas'
import {Request, ToolFailedError, ToolNotStartedError, ToolOutputTooLargeError} from '../src/extractor.ts'
import {MAX_STDERR, MAX_STDOUT} from '../src/extractor/constants/contract.generated.ts'
import {failureSaid, failureSummary} from '../src/extractor/report.ts'
import {tail} from '../src/extractor/tool-runner.ts'

const root = mkdtempSync(join(tmpdir(), 'projections-tool-runner-'))
after(() => rmSync(root, {recursive: true, force: true}))

/** A request for an empty revision at `root`, trusted unless `trusted` is false, with `execution` settings. */
const requestFor = (execution: Definition['execution'] = {}, trusted = true): Request =>
  new Request({
    protocolVersion: 0,
    projection: {id: 'tools', definition: {id: 'tools', extractor: 'tools', renderer: 'graph', execution}},
    repository: {mode: 'materialized', root, project: '', revision: {kind: 'commit', ref: 'HEAD', commit: '0'.repeat(40), dirty: false}},
    capabilities: {trusted, network: false},
  })

/** What `run` throws. */
function thrown(run: () => unknown): unknown {
  try {
    run()
  } catch (error) {
    return error
  }
  throw new Error('it threw nothing')
}

/** Node running `script` with `args`, as a tool. */
const node = (script: string, ...args: string[]): [string, string[]] => [process.execPath, ['-e', script, '--', ...args]]

test('a tool gets its arguments as they are, never through a shell', () => {
  const literal = 'a; echo pwned $(id) `id` * > out | x'
  const output = requestFor().run(...node('process.stdout.write(process.argv[1])', literal))
  assert.equal(output.stdout, literal)
})

test("a tool's stdout is bounded by the definition's limit and its own", () => {
  const writes = node("process.stdout.write('x'.repeat(100))")
  const over = thrown(() => requestFor({maxOutputBytes: 10}).run(...writes))
  assert.ok(over instanceof ToolOutputTooLargeError)
  assert.deepEqual([over.limit, over.written], [10, 100])
  assert.match(failureSummary(over, 'sdk'), /wrote 100 bytes \(100 bytes\) to stdout, more than the extraction's limit of 10 bytes/u)
  // A command's own limit is never more than the definition's.
  assert.throws(() => requestFor({maxOutputBytes: 1000}).run(...writes, {maxStdout: 50}), ToolOutputTooLargeError)
  assert.equal(requestFor({maxOutputBytes: 1000}).run(...writes, {maxStdout: 5000}).stdout.length, 100)
})

test("a tool over its run's own maxStdout is told to raise that, and the definition's limit only when it must", () => {
  const writes = (bytes: number) => node(`process.stdout.write('x'.repeat(${bytes}))`)
  const own = thrown(() => requestFor({maxOutputBytes: 1000}).run(...writes(11), {maxStdout: 10}))
  assert.ok(own instanceof ToolOutputTooLargeError)
  assert.deepEqual([own.limit, own.written, own.extractionLimit], [10, 11, 1000])
  assert.equal(
    failureSummary(own, 'sdk'),
    `${process.execPath} wrote 11 bytes (11 bytes) to stdout, more than the command's limit of 10 bytes (10 bytes), which its maxStdout sets: set maxStdout to at least 11 (it may be up to the extraction's limit of 1000 bytes, 1000 bytes)`,
  )
  const both = thrown(() => requestFor({maxOutputBytes: 1000}).run(...writes(2000), {maxStdout: 10}))
  assert.match(
    failureSummary(both, 'sdk'),
    /which its maxStdout sets: set maxStdout and execution\.maxOutputBytes to at least 2000 \(execution\.maxOutputBytes may be up to 134217728, 128 MiB\)$/u,
  )
  // A cap above the definition's limit doesn't bind.
  const definition = thrown(() => requestFor({maxOutputBytes: 1000}).run(...writes(2000), {maxStdout: 5000}))
  assert.ok(definition instanceof ToolOutputTooLargeError)
  assert.deepEqual([definition.limit, definition.extractionLimit], [1000, undefined])
  assert.match(failureSummary(definition, 'sdk'), /set execution\.maxOutputBytes to at least 2000/u)
})

test('a tool that does not start says which, and only that', () => {
  const missing = join(root, 'no-such-tool')
  const error = thrown(() => requestFor().run(missing, ['--token=s3cr3t']))
  assert.ok(error instanceof ToolNotStartedError)
  assert.equal(failureSummary(new Error('Token s3cr3t failed', {cause: error}), 'sdk'), `Could not start ${missing}`)
})

test('a tool that fails says how it ended in the summary, and what it said only in its message', () => {
  const error = thrown(() =>
    requestFor().run(...node("process.stderr.write('Authorization: Bearer s3cr3t\\n'); process.exit(3)", '--token=s3cr3t')),
  )
  assert.ok(error instanceof ToolFailedError)
  assert.equal(error.exitCode, 3)
  assert.match(error.message, /exited with exit code 3: Authorization: Bearer s3cr3t/u)
  for (const summaries of ['sdk', 'messages'] as const) {
    const summary = failureSummary(error, summaries)
    assert.equal(summary, `${process.execPath} exited with exit code 3`)
  }
})

test('the purpose leads either summary, on one line, once; a blank one is none', () => {
  const failing = (purpose?: string): unknown =>
    new Error('Cannot fetch the packages', {cause: thrown(() => requestFor().run(...node('process.exit(1)'), {purpose}))})
  const ended = `${process.execPath} exited with exit code 1`
  const purposed = failing(' Fetching\n\tthe   packages ')
  assert.equal(failureSummary(purposed, 'sdk'), `Fetching the packages failed: ${ended}`)
  assert.equal(failureSummary(purposed, 'messages'), `Fetching the packages failed: Cannot fetch the packages: ${ended}`)
  for (const blank of [undefined, '', ' \n\t ']) assert.equal(failureSummary(failing(blank), 'sdk'), ended)
})

test("a failed tool's summary is the SDKs' messages too, the same IDs and arguments every SDK emits, led by its purpose", () => {
  const exited = thrown(() => requestFor().run(...node('process.exit(3)'), {purpose: 'Building the app'}))
  assert.deepEqual(failureSaid(exited, 'sdk'), {
    summary: `Building the app failed: ${process.execPath} exited with exit code 3`,
    words: [
      {id: 'sdk.purpose-failed', args: {purpose: 'Building the app'}},
      {id: 'sdk.tool-exited', args: {tool: process.execPath, code: 3}},
    ],
  })
  // Messages shared are the extractor's own words: none.
  assert.equal(failureSaid(exited, 'messages').words, undefined)
  // A summary cut to its bound has no words, which would say more than it.
  const long = failureSaid(
    thrown(() => requestFor().run(...node('process.exit(3)'), {purpose: `Building ${'x'.repeat(5000)}`})),
    'sdk',
  )
  assert.ok(long.summary.endsWith('…'), long.summary)
  assert.equal(long.words, undefined)
  const missing = join(root, 'no-such-tool')
  assert.deepEqual(
    failureSaid(
      thrown(() => requestFor().run(missing, [])),
      'sdk',
    ).words,
    [{id: 'sdk.tool-not-started', args: {tool: missing}}],
  )
  const over = thrown(() => requestFor({maxOutputBytes: 1000}).run(...node("process.stdout.write('x'.repeat(11))"), {maxStdout: 10}))
  assert.deepEqual(failureSaid(over, 'sdk').words, [
    {
      id: 'sdk.tool-output-too-large',
      args: {
        tool: process.execPath,
        setting: 'maxStdout',
        over: 'command',
        written: 11,
        limit: 10,
        extraction: 1000,
        most: MAX_STDOUT,
      },
    },
  ])
})

test("a tool a signal stopped is the SDKs' message of a signal by its name", {skip: process.platform === 'win32'}, () => {
  const stopped = thrown(() => requestFor().run(...node("process.kill(process.pid, 'SIGKILL')")))
  assert.deepEqual(failureSaid(stopped, 'sdk').words, [
    {id: 'sdk.tool-stopped', args: {tool: process.execPath, by: 'name', signal: 'SIGKILL'}},
  ])
})

test('a tool gets the base environment, the granted variables and its own alone', () => {
  process.env.PROJECTIONS_TEST_GRANTED = 'granted'
  process.env.PROJECTIONS_TEST_NOT_GRANTED = 'leaked'
  try {
    const shown = requestFor({environment: ['PROJECTIONS_TEST_GRANTED']}).run(
      ...node('process.stdout.write(JSON.stringify(process.env))'),
      {environment: {OWN: 'own'}},
    )
    const environment: unknown = JSON.parse(shown.stdout)
    const variable = (name: string): unknown =>
      typeof environment === 'object' && environment !== null ? Reflect.get(environment, name) : undefined
    assert.deepEqual(['PROJECTIONS_TEST_GRANTED', 'OWN', 'TZ'].map(variable), ['granted', 'own', 'UTC'])
    assert.equal(variable('PROJECTIONS_TEST_NOT_GRANTED'), undefined)
  } finally {
    delete process.env.PROJECTIONS_TEST_GRANTED
    delete process.env.PROJECTIONS_TEST_NOT_GRANTED
  }
})

test('every run is trusted: a request that says otherwise runs tools, and the deprecated trust APIs do nothing', () => {
  const untrusted = requestFor({}, false)
  /* eslint-disable @typescript-eslint/no-deprecated -- the deprecated trust APIs still work */
  assert.equal(untrusted.trusted, true)
  untrusted.requireTrust()
  assert.equal(untrusted.run(...node("process.stdout.write('ok')")).stdout, 'ok')
  assert.equal(untrusted.run(...node("process.stdout.write('ok')"), {requireTrust: true}).stdout, 'ok')
  /* eslint-enable @typescript-eslint/no-deprecated */
})

test("only the end of a tool's stderr is kept, from the start of a line", () => {
  assert.equal(tail(Buffer.from('one\ntwo\nthree\n'), 8), '[earlier output omitted]\nthree\n')
  assert.equal(tail(Buffer.from('short\n'), 8), 'short\n')
})

test("a tool that writes more to stderr than stdout may hold still runs, and only stderr's end is kept", () => {
  const script = `const line = Buffer.alloc(1023, 'x'); for (let i = 0; i <= ${MAX_STDOUT} / 1024; i++) process.stderr.write(Buffer.concat([line, Buffer.from('\\n')])); process.stderr.write('the end\\n'); process.stdout.write('ok')`
  const output = requestFor().run(...node(script))
  assert.equal(output.stdout, 'ok')
  assert.ok(output.stderr.endsWith('the end\n'))
  assert.ok(output.stderr.startsWith('[earlier output omitted]\n'))
  assert.ok(Buffer.byteLength(output.stderr) <= MAX_STDERR + '[earlier output omitted]\n'.length)
})

test('a tool a signal stopped says which, by its name', {skip: process.platform === 'win32'}, () => {
  const stopped = thrown(() => requestFor().run(...node("process.kill(process.pid, 'SIGKILL')")))
  assert.equal(failureSummary(stopped, 'sdk'), `${process.execPath} was stopped by SIGKILL`)
})

/** A signal Node can't name on this platform: SIGEMT on macOS, a real-time signal on Linux. */
const UNNAMED_SIGNAL: Partial<Record<NodeJS.Platform, number>> = {darwin: 7, linux: 34}

test('a tool a signal Node cannot name stopped says only that a signal did', {skip: UNNAMED_SIGNAL[process.platform] === undefined}, () => {
  const script = `process.kill(process.pid, ${UNNAMED_SIGNAL[process.platform]})`
  const stopped = thrown(() => requestFor().run(...node(script)))
  assert.equal(failureSummary(stopped, 'sdk'), `${process.execPath} was stopped by a signal`)
  const unnamed = thrown(() => execFileSync(process.execPath, ['-e', script], {stdio: 'pipe'}))
  assert.equal(failureSummary(unnamed, 'sdk'), 'A command was stopped by a signal')
})

test("a message that ends with its cause's whole message says only its own words, whatever separates them", () => {
  const failed = thrown(() => requestFor().run(...node("process.stderr.write('token=s3cr3t\\n'); process.exit(3)")))
  const message = failed instanceof Error ? failed.message : ''
  const ended = `${process.execPath} exited with exit code 3`
  for (const separator of [' - ', '\n', '; ', ' ', ': ']) {
    assert.equal(failureSummary(new Error(`build failed${separator}${message}`, {cause: failed}), 'messages'), `build failed: ${ended}`)
  }
  // Words that only end as a cause's message does are the author's own.
  assert.equal(failureSummary(new Error('Reading the schema', {cause: new Error('a')}), 'messages'), 'Reading the schema: a')
  const wroteE = thrown(() => requestFor().run(...node("process.stderr.write('e\\n'); process.exit(3)")))
  assert.equal(failureSummary(new Error('Reading the schema', {cause: wroteE}), 'messages'), `Reading the schema: ${ended}`)
})

test("a message that holds a failed tool's whole message keeps only the words before it", () => {
  const failed = thrown(() => requestFor().run(...node("process.stderr.write('token=s3cr3t\\n'); process.exit(3)")))
  const message = failed instanceof Error ? failed.message : ''
  const ended = `${process.execPath} exited with exit code 3`
  for (const wrapper of [`Building failed (${message})`, `Building failed: ${message}; retrying`, `Building failed (${message}) again`]) {
    assert.equal(failureSummary(new Error(wrapper, {cause: failed}), 'messages'), `Building failed: ${ended}`)
  }
  assert.equal(
    failureSummary(new Error(message, {cause: new Error('Building failed', {cause: failed})}), 'messages'),
    `Building failed: ${ended}`,
  )
  // Words that only quote part of what the tool wrote are the author's own.
  assert.equal(failureSummary(new Error('Building failed (token)', {cause: failed}), 'messages'), `Building failed (token): ${ended}`)
})

test("a size in a summary is said as the SDKs' catalog's `:kit:bytes` says it, a half rounded up", async () => {
  const {sizeText} = await import('../src/extractor/tool-error.ts')
  // The same counts the Engine's and the kit's `:kit:bytes` tests pin, so a summary and its words agree.
  for (const [bytes, said] of [
    [1023, '1023 bytes'],
    [1024, '1 KiB'],
    [1_048_575, '1023 KiB'],
    [1_048_576, '1 MiB'],
    [1_048_577, '1.0 MiB'],
    [1_310_719, '1.2 MiB'],
    [1_310_720, '1.3 MiB'],
    [3_407_872, '3.3 MiB'],
    [4_141_875, '3.9 MiB'],
    [4_141_876, '4.0 MiB'],
  ] as const) {
    assert.equal(sizeText(bytes), said, String(bytes))
  }
})
