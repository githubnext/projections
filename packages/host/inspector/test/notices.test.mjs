import {test} from 'node:test'
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {failureMessage, missingInputNotice, missingInputNotices, noticeMemoryOf, noticesAbout, reported} from '../dist/ui/notices.js'
import {FailureCard} from '../dist/ui/app/cards.js'
import {subjectPresence} from '@githubnext/projections-renderer-sdk/presentation'

const noop = () => undefined

const before = '07f32353aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
const after = 'd9ac67b0bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb'
const schema = 'packages/api/prisma/schema.prisma'
const documentAt = (commit, entities, missingInputs) => ({
  projection: {id: 'database', title: 'API database schema', renderer: 'database'},
  extraction: {protocolVersion: 0, schema: 'database/v0', entities, relationships: [], ...(missingInputs ? {missingInputs} : {})},
  provenance: {revision: {kind: 'commit', ref: commit, commit, dirty: false}},
})
const table = {id: 'table:/User', kind: 'table', label: 'User', data: {}}
const cases = JSON.parse(readFileSync(new URL('../../../schemas/fixtures/missing-input-notices.json', import.meta.url), 'utf8'))

test('missing inputs are worded, and presence inferred, as the CLI does: the shared cases', () => {
  for (const {id, before: from, after: to, presence, notices} of cases.comparisons) {
    assert.equal(subjectPresence({before: from.extraction, after: to.extraction}).change, presence, id)
    assert.deepEqual(missingInputNotices(from, to), notices, id)
  }
  for (const {id, document, presence, notice} of cases.extractions) {
    assert.equal(subjectPresence({after: document.extraction}).change, presence, id)
    assert.equal(missingInputNotice(document), notice ?? undefined, id)
  }
})

test('a pattern that matches no files says so, rather than that it does not exist, as the CLI words it', () => {
  assert.deepEqual(
    missingInputNotices(documentAt(before, [table], ['src/*.ts', 'tsconfig.json']), documentAt(after, [table], ['src/*.ts'])),
    [
      "`tsconfig.json` doesn't exist at `07f32353`, so its contents show as added.",
      '`src/*.ts` matches no files at `07f32353` or `d9ac67b0`, so there is nothing of it to compare.',
    ],
  )
  assert.deepEqual(missingInputNotices(documentAt(before, [table], ['a/*.ts', 'b/*.ts']), documentAt(after, [table])), [
    '`a/*.ts` and `b/*.ts` match no files at `07f32353`, so the contents of the files they match show as added.',
  ])
  assert.equal(
    missingInputNotice(documentAt(before, [], ['src/*.ts', 'tsconfig.json'])),
    "Projection `database` has nothing to show at `07f32353`: `tsconfig.json` doesn't exist and `src/*.ts` matches no files there.",
  )
  assert.equal(
    missingInputNotice(documentAt(before, [table], ['src/*.ts'])),
    "`src/*.ts` matches no files at `07f32353`, so the contents of the files it matches aren't shown.",
  )
})

test("the failure panel shows the extractor's message once, never the runner executable's absolute path", () => {
  const binary = '/opt/checkouts/projections/opensource/packages/cli/dist/projections'
  const extractorMessage = `Extractor prisma-schema: ${schema} is not a file of the examined revision`
  assert.equal(failureMessage(`${binary} exited with exit status: 1: ${extractorMessage}\n${extractorMessage}\n`), extractorMessage)
  assert.equal(failureMessage(`${binary} exited with exit status: 1`), 'projections exited with exit status: 1')
  assert.equal(failureMessage(extractorMessage), extractorMessage)
  const job = {
    id: 'job',
    status: 'failed',
    diagnostics: [
      {severity: 'error', code: 'RUNNER_ERROR', path: '', message: `${binary} exited with exit status: 1: ${extractorMessage}\n`},
    ],
    outputs: [{stdout: '', stderr: `${extractorMessage}\n`}],
  }
  const html = renderToStaticMarkup(
    createElement(FailureCard, {
      side: 'Before',
      reference: before,
      job,
      previous: false,
      other: 'after (main)',
      onDiagnostics: noop,
      onRawOutput: noop,
    }),
  )
  assert.ok(!html.includes(binary), html)
  assert.ok(!html.includes('/opt/'), html)
  assert.equal(html.split('is not a file of the examined revision').length - 1, 2, 'the message and its tooltip, once each')
  assert.ok(html.includes('Raw output'), html)
})

test('a failure reports the line that says what went wrong: Node, Python and Rust, never a location', () => {
  const node = [
    'node:internal/modules/cjs/loader:1607',
    '  throw err;',
    '  ^',
    '',
    "Error: Cannot find module '/repo/tools/missing-extractor.js'",
    '    at Module._resolveFilename (node:internal/modules/cjs/loader:1604:15)',
    'Require stack:',
    '- /repo/tools/run.js',
    '',
    'Node.js v26.12.1',
  ].join('\n')
  assert.equal(reported(node), "Error: Cannot find module '/repo/tools/missing-extractor.js'")
  assert.equal(
    failureMessage(`/opt/checkouts/projections exited with exit status: 1: ${node}`),
    "Error: Cannot find module '/repo/tools/missing-extractor.js'",
  )
  const python = [
    'Traceback (most recent call last):',
    '  File "/repo/tools/extract-flags.py", line 4, in <module>',
    '    import yaml',
    '    ^^^^^^^^^^^',
    "ModuleNotFoundError: No module named 'yaml'",
  ].join('\n')
  assert.equal(reported(python), "ModuleNotFoundError: No module named 'yaml'")
  const panic = [
    "thread 'main' panicked at src/main.rs:12:5:",
    'called `Option::unwrap()` on a `None` value',
    'note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace',
  ].join('\n')
  assert.equal(reported(panic), 'called `Option::unwrap()` on a `None` value')
  assert.equal(reported("thread 'main' panicked at 'no flags file', src/main.rs:12:5"), 'no flags file')
  assert.equal(
    reported('Extractor prisma-schema: Invalid Prisma schema at schema.prisma:89\nerror: could not compile'),
    'Extractor prisma-schema: Invalid Prisma schema at schema.prisma:89',
  )
  assert.equal(reported('src/main.rs:3:5\n\n'), undefined)
})

test("a pull request's page keeps the notice naming the saved sides in About this projection, as it names them itself", () => {
  const sides =
    'Compared saved extractions: before is base.json (extracted from commit 3b7252bf9762), after is head.json (extracted from commit 4bc72458a380).'
  const other = 'The compared revisions define this projection differently: the after revision adds an input.'
  assert.deepEqual(noticesAbout([sides, other], true), {notices: [other], aboutNotices: [sides]})
  // Anywhere else it is a band, as every notice is.
  assert.deepEqual(noticesAbout([sides, other], false), {notices: [sides, other]})
})

test("dismissed notices are remembered under the shown document's projection, and a view without a repository shares none", () => {
  assert.deepEqual(noticeMemoryOf('repo', 'deps', 'local'), {key: 'inspector:repo:deps', storage: 'local'})
  assert.notDeepEqual(noticeMemoryOf('repo', 'deps', 'local'), noticeMemoryOf('repo', 'api', 'local'))
  assert.equal(noticeMemoryOf('', 'deps', 'local').storage, 'page')
})
