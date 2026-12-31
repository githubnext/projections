import assert from 'node:assert/strict'
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {dirname, join} from 'node:path'
import test from 'node:test'
import {markersIn} from '../src/lib/deprecation-markers.ts'
import {deprecationProblems} from '../src/lib/deprecations.ts'

/** A repository with `files`, and `.deprecations.yaml` listing `entries` (each a YAML mapping's lines). */
function repository(files: Record<string, string>, entries: string[][]): string {
  const root = mkdtempSync(join(tmpdir(), 'tools-deprecations-'))
  const ledger = ['deprecations:', ...entries.flatMap(lines => lines.map((line, index) => `${index ? '    ' : '  - '}${line}`)), '']
  for (const [path, text] of Object.entries({...files, '.deprecations.yaml': ledger.join('\n')})) {
    mkdirSync(dirname(join(root, path)), {recursive: true})
    writeFileSync(join(root, path), text)
  }
  return root
}

/** An entry's lines: valid unless `fields` say otherwise. */
const entry = (id: string, fields: Record<string, string> = {}) =>
  Object.entries({
    id,
    kind: 'api',
    what: 'The `old` function.',
    replacement: '"`new`."',
    deprecated: '0.1.0',
    remove: '0.2.0',
    locations: '[src/old.ts]',
    ...fields,
  }).map(([key, value]) => `${key}: ${value}`)

/** Each problem as `file:line message`, for comparing. */
function problems(root: string): string[] {
  return deprecationProblems(root).map(({file, line, message}) => `${file}:${line ?? ''} ${message}`)
}

test('a valid ledger whose locations match, with every marker naming an entry, has no problems', () => {
  const root = repository(
    {
      'src/old.ts': 'export const old = 1\n',
      'packages/kit/src/old.ts':
        '/**\n * The old way.\n *\n * @deprecated Use `new`, which says more (deprecations:\n * old-function).\n */\nexport const old = 1\n',
      'packages/sdk/src/lib.rs':
        '#[deprecated(\n    since = "0.1.0",\n    note = "use `new` \\\n            (deprecations: old-function)"\n)]\npub fn old() {}\n',
    },
    [
      entry('old-function', {
        locations: "[src/old.ts, {path: 'packages/*/src/*.ts', contains: export const old}, packages/sdk, 'packages/*']",
      }),
    ],
  )
  try {
    assert.deepEqual(problems(root), [])
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("an entry that breaks the schema, repeats an ID, isn't removed after it was deprecated or has a stale location is reported at its line", () => {
  const root = repository({'src/old.ts': 'export const old = 1\n'}, [
    entry('bad-version', {remove: "'0.2'"}),
    entry('twice'),
    entry('twice'),
    entry('too-soon', {remove: '0.1.0'}),
    entry('gone', {locations: "[src/missing.ts, {path: src/old.ts, contains: older}, 'src/*.mjs']"}),
  ])
  try {
    const found = problems(root)
    assert.equal(found.length, 6, found.join('\n'))
    assert.match(found[0] ?? '', /^\.deprecations\.yaml:2 \/deprecations\/0\/remove must match pattern/u)
    assert.match(found[1] ?? '', /^\.deprecations\.yaml:16 twice is listed twice/u)
    assert.match(found[2] ?? '', /^\.deprecations\.yaml:23 too-soon is removed by 0\.1\.0, which isn't later than 0\.1\.0/u)
    assert.match(found[3] ?? '', /^\.deprecations\.yaml:30 gone: src\/missing\.ts matches nothing/u)
    assert.match(found[4] ?? '', /gone: src\/old\.ts doesn't contain older/u)
    assert.match(found[5] ?? '', /gone: src\/\*\.mjs matches nothing/u)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('a missing ledger is a problem, and an empty one is not', () => {
  const root = mkdtempSync(join(tmpdir(), 'tools-deprecations-'))
  try {
    assert.match(problems(root).join('\n'), /^\.deprecations\.yaml: \.deprecations\.yaml is missing/u)
    writeFileSync(join(root, '.deprecations.yaml'), 'deprecations: []\n')
    assert.deepEqual(problems(root), [])
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('a marker in shipped code that names no entry, or one the ledger lacks, fails; tests and fixtures are skipped', () => {
  const root = repository(
    {
      'src/old.ts': '',
      'packages/kit/src/a.ts': '/** @deprecated Use `new`. */\nexport const a = 1\n',
      'packages/kit/src/b.ts': '/** @deprecated Use `new` (deprecations: unknown-thing). */\nexport const b = 1\n',
      'packages/kit/src/c.test.ts': '/** @deprecated Use `new`. */\nexport const c = 1\n',
      'packages/kit/src/e.d.ts': '/**\n  The old way.\n\n  @deprecated Use `new`.\n*/\nexport declare const e: number\n',
      'packages/kit/tests/fixtures/d.rs': '#[deprecated]\npub fn d() {}\n',
    },
    [entry('old-function')],
  )
  try {
    assert.deepEqual(problems(root), [
      "packages/kit/src/a.ts:1 This deprecation marker names no entry in .deprecations.yaml: add one there and name it in the marker's text, (deprecations: <id>)",
      "packages/kit/src/b.ts:1 This deprecation marker names unknown-thing, which .deprecations.yaml doesn't list: add its entry, or name the right one",
      "packages/kit/src/e.d.ts:4 This deprecation marker names no entry in .deprecations.yaml: add one there and name it in the marker's text, (deprecations: <id>)",
    ])
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("each language's marker is read with the entry its message names, and prose that mentions one isn't a marker", () => {
  const ids = (file: string, text: string) => markersIn(file, text).map(marker => marker.id ?? 'none')
  assert.deepEqual(ids('a.ts', "/** A tag such as `@deprecated Use other.` isn't one. */\n"), [])
  assert.deepEqual(ids('a.ts', '/**\n * @deprecated Use `new`.\n * @see (deprecations: elsewhere)\n */\n'), ['none'])
  assert.deepEqual(ids('a.ts', 'const tag = `\n@deprecated in a string\n`\n/* @deprecated in a plain comment */\n'), [])
  assert.deepEqual(ids('a.rs', '#[deprecated]\nfn a() {}\n'), ['none'])
  assert.deepEqual(ids('a.cs', '// Attribute lists (`[Obsolete]`) first.\n[Obsolete("Use B (deprecations: b-type)")]\nclass A {}\n'), [
    'b-type',
  ])
  assert.deepEqual(ids('a.go', '// A is old.\n//\n// Deprecated: use B\n// (deprecations: b-func).\nfunc A() {}\n'), ['b-func'])
  assert.deepEqual(
    ids('a.swift', '@available(*, deprecated, message: "Use b (deprecations: b-func)")\n@available(macOS 14, *)\nfunc a() {}\n'),
    ['b-func'],
  )
  assert.deepEqual(ids('a.swift', '@available(macOS, introduced: 14.0, message: "Replaces a deprecated API")\nfunc a() {}\n'), [])
  assert.deepEqual(
    ids(
      'a.py',
      'warnings.warn(\n    "a is old (deprecations: b-func)",\n    category=DeprecationWarning,\n)\nwarnings.warn("DeprecationWarning is disabled", UserWarning)\n',
    ),
    ['b-func'],
  )
  assert.deepEqual(ids('a.php', "#[\\Deprecated('Use b() (deprecations: b-func)')]\nfunction a() {}\n"), ['b-func'])
  assert.deepEqual(ids('a.ex', '@deprecated "Use b/0 (deprecations: b-func)"\ndef a, do: 1\n'), ['b-func'])
})
