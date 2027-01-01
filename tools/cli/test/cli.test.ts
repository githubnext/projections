// The commands through incur, in-process, against the fixture repository: output envelopes, schemas and exit codes.
import assert from 'node:assert/strict'
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import test from 'node:test'
import {arrayOf, either, isBoolean, isNumber, isRecord, isString, oneOf, optional, parseJson, shape, type Guard} from '../src/lib/guards.ts'

// The CLI reads the root when it loads, so it is imported after setting it.
process.env.TOOLS_ROOT = fileURLToPath(new URL('fixtures/repo/', import.meta.url))
const {default: cli, exitCodes} = await import('../src/cli.ts')

async function run(argv: string[]): Promise<{output: string; exit: number}> {
  let output = ''
  let exit = 0
  const before = process.exitCode
  process.exitCode = undefined
  await cli.serve(argv, {
    stdout: text => {
      output += text
    },
    exit: code => {
      exit = code
    },
  })
  // eslint-disable-next-line @typescript-eslint/no-unnecessary-condition, @typescript-eslint/no-unnecessary-type-conversion -- serve sets it during the await
  exit ||= Number(process.exitCode ?? 0)
  process.exitCode = before
  return {output, exit}
}

/** Runs `work` with standard output reporting a terminal, as incur reads it to choose output for people. */
async function asTerminal<T>(work: () => Promise<T>): Promise<T> {
  const own = Object.getOwnPropertyDescriptor(process.stdout, 'isTTY')
  Object.defineProperty(process.stdout, 'isTTY', {value: true, configurable: true})
  try {
    return await work()
  } finally {
    if (own) Object.defineProperty(process.stdout, 'isTTY', own)
    else Reflect.deleteProperty(process.stdout, 'isTTY')
  }
}

// What a command prints with --json: its report, or the envelope of the error that stopped it. Each guard names the
// fields its test reads, so a report that loses one fails where it is parsed.
const failed = shape({code: isString, message: isString, hint: optional(isString)})
const strings = arrayOf(isString)

async function runJson<T>(argv: string[], guard: Guard<T>): Promise<{json: T; exit: number}> {
  const {output, exit} = await run(argv)
  return {json: parseJson(output, guard, `${argv.join(' ')}'s output`), exit}
}

test('map: every unit with its description, flag and dependencies', async () => {
  const {json, exit} = await runJson(['map', '--json'], shape({count: isNumber, units: arrayOf(isRecord)}))
  assert.equal(exit, 0)
  assert.equal(json.count, 4)
  assert.deepEqual(json.units[0], {
    path: 'app',
    kind: 'npm+crate',
    name: '@fixture/app, fixture-app',
    description: 'The app, with code and a link.',
    flag: 'description from first paragraph; add front matter',
    dependsOn: ['core', 'libs/a'],
  })
  assert.equal((await runJson(['map', 'libs', '--json'], shape({count: isNumber}))).json.count, 2)
})

test('explain: owner, nearby tests, generated files and checks', async () => {
  const explained = shape({
    owner: shape({path: optional(isString), kind: isString}),
    tests: strings,
    generated: either(oneOf(false), shape({note: isString})),
    run: strings,
  })
  const source = (await runJson(['explain', 'app/src/main.ts', '--json'], explained)).json
  assert.equal(source.owner.path, 'app')
  assert.deepEqual(source.tests, ['app/test/main.test.ts', 'app/test/'])
  assert.equal(source.generated, false)
  assert.ok(source.run.includes('npm run tools -- test app'))
  const generated = (await runJson(['explain', 'gen/out.ts', '--json'], explained)).json
  assert.equal(generated.owner.kind, 'repository')
  assert.ok(generated.generated !== false)
  assert.equal(generated.generated.note, "Don't edit by hand.")
})

test('docs search ranks titles and sections; docs read finds by title and prints one section', async () => {
  const read = shape({path: isString, text: isString, truncated: isBoolean, headings: optional(strings)})
  const search = (
    await runJson(
      ['docs', 'search', 'install widgets', '--json'],
      shape({hits: arrayOf(shape({path: isString, section: optional(isString)})), next: strings}),
    )
  ).json
  const [hit] = search.hits
  const [next] = search.next
  assert.ok(hit && next)
  assert.equal(hit.path, 'docs/guide.md')
  assert.equal(hit.section, 'Installing widgets')
  assert.match(next, /docs read docs\/guide\.md --section "Installing widgets"/u)
  const content = (await runJson(['docs', 'read', 'guide', '--section', 'Removing', '--json'], read)).json
  assert.deepEqual(
    {path: content.path, text: content.text, truncated: content.truncated},
    {path: 'docs/guide.md', text: 'Remove things.', truncated: false},
  )
  const truncated = (await runJson(['docs', 'read', 'docs/guide.md', '--max-lines', '3', '--json'], read)).json
  assert.equal(truncated.truncated, true)
  assert.deepEqual(truncated.headings, ['Installing widgets', 'Removing'])
})

test('usage errors exit 2 with a hint', async () => {
  const unknownDoc = await runJson(['docs', 'read', 'nothing-like-this', '--json'], failed)
  assert.equal(unknownDoc.exit, exitCodes.usage)
  assert.equal(unknownDoc.json.code, 'USAGE')
  const unknownGate = await runJson(['check', '--only', 'nope', '--json'], failed)
  assert.equal(unknownGate.exit, exitCodes.usage)
  assert.match(unknownGate.json.message, /Unknown gate nope/u)
})

test('install --project stops at a renderer still on the former SDK name, before packing or changing anything', async () => {
  // Not a dry run: the usage error comes before any part installs.
  const renderer = mkdtempSync(join(tmpdir(), 'renderer-'))
  const manifest = `${JSON.stringify({name: 'renderer', dependencies: {'@githubnext/projections': 'file:../gone.tgz'}}, null, 2)}\n`
  writeFileSync(join(renderer, 'package.json'), manifest)
  try {
    const {json, exit} = await runJson(['install', '--only', 'npm', '--project', renderer, '--json'], failed)
    assert.equal(exit, exitCodes.usage)
    assert.match(json.message, /depends on @githubnext\/projections, which was renamed @githubnext\/projections-sdk/u)
    // The one-line fix and the import rewrite reach the person, in JSON and in text.
    assert.match(json.hint ?? '', /npm pkg delete "?dependencies\.@githubnext\/projections"? --prefix /u)
    assert.match(json.hint ?? '', /replace @githubnext\/projections\/ with @githubnext\/projections-sdk\//u)
    // incur writes for people only to a terminal: without one (CI), it writes TOON.
    const text = await asTerminal(() => run(['install', '--only', 'npm', '--project', renderer]))
    assert.equal(text.exit, exitCodes.usage)
    assert.match(text.output, /^Hint: Remove the former dependency with npm pkg delete .*--prefix /mu)
    assert.equal(readFileSync(join(renderer, 'package.json'), 'utf8'), manifest)
  } finally {
    rmSync(renderer, {recursive: true, force: true})
  }
})

test('check: a failing gate reports {file, line, message} and next, and exits 1', async () => {
  const {json, exit} = await runJson(
    ['check', '--only', 'readmes', '--json'],
    shape({
      status: isString,
      gates: arrayOf(shape({seconds: isNumber})),
      failures: arrayOf(shape({problems: arrayOf(shape({file: optional(isString), line: optional(isNumber)}))})),
      next: strings,
    }),
  )
  assert.equal(exit, exitCodes.failures)
  assert.equal(json.status, 'fail')
  const [gate] = json.gates
  const [failure] = json.failures
  assert.ok(gate && failure)
  assert.deepEqual(json.gates, [{gate: 'readmes', status: 'fail', seconds: gate.seconds, note: '2 problems'}])
  assert.deepEqual(
    failure.problems.map(problem => [problem.file, problem.line]),
    [
      ['app/README.md', 1],
      ['libs/b/README.md', 1],
    ],
  )
  assert.equal(json.next.includes('npm run tools -- explain app/README.md'), true)
})

test('context reads purpose and decisions from the documents', async () => {
  const {json} = await runJson(
    ['context', '--json'],
    shape({purpose: isString, decisions: strings, areas: arrayOf(shape({path: isString, packages: isNumber}))}),
  )
  assert.equal(json.purpose, 'A fixture repository for the tools tests. It has two lines.')
  assert.deepEqual(json.decisions, [
    '0001 Keep the core pure.',
    '0002 Never edit generated files by hand.',
    '0004 Cache on disk',
    '0005 Run code like a test runner',
  ])
  assert.deepEqual(
    json.areas.map(area => [area.path, area.packages]),
    [
      ['app', 1],
      ['core', 1],
      ['libs', 2],
    ],
  )
})

test('generated: the fixture marker is unregistered, which fails the listing', async () => {
  const {json, exit} = await runJson(['generated', '--json'], shape({unregistered: strings}))
  assert.deepEqual(json.unregistered, ['gen/out.ts'])
  assert.equal(exit, exitCodes.failures)
})

test('feedback drafts without submitting: a title, a body and a prefilled URL', async () => {
  const {json, exit} = await runJson(
    ['feedback', 'map misses a crate', '--error', 'nothing', '--json'],
    shape({status: isString, draft: shape({title: isString}), url: isString}),
  )
  assert.equal(exit, 0)
  assert.equal(json.status, 'draft')
  assert.equal(json.draft.title, '[agent feedback] map misses a crate')
  assert.match(json.url, /^https:\/\/github\.com\/githubnext\/projections\/issues\/new\?template=agent-feedback\.yml&/u)
})

test('update shadcn: without the updater script it is a missing prerequisite (exit 3)', async () => {
  const {json, exit} = await runJson(['update', 'shadcn', '--check', '--json'], failed)
  assert.equal(exit, exitCodes.prerequisite)
  assert.equal(json.code, 'PREREQUISITE')
})

test('the manifest lists every command', async () => {
  const {output} = await run(['--llms'])
  for (const command of [
    'context',
    'map',
    'explain',
    'docs search',
    'docs read',
    'doctor',
    'affected',
    'check',
    'test',
    'generated',
    'fix',
    'feedback',
    'update shadcn',
  ]) {
    assert.match(output, new RegExp(`\\| \`tools ${command}[\` ]`), command)
  }
})
