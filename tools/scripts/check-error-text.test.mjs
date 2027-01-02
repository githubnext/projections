import assert from 'node:assert/strict'
import test from 'node:test'
import {findings, problems} from './check-error-text.mjs'

const found = files => findings(Object.keys(files), path => files[path])

test('code that matches the words of a message or of what a process printed is found, in each language', () => {
  const hits = found({
    'src/run.mjs': "if (/unexpected argument '--apng'/u.test(String(result.stderr ?? ''))) retry()\n",
    'src/lib.ts': "const exists = error.message.includes('already exists')\n",
    'src/lib.rs': 'fn conflict(error: &anyhow::Error) -> bool {\n    error.to_string().contains("changed since")\n}\n',
    'src/said.rs': 'let gone = stderr.contains("HTTP 404");\nlet full = format!("{error:#}").starts_with("disk");\n',
    '.github/workflows/tag.yml': '        if [[ "$found" == *"(HTTP 404)"* ]]; then\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    ['src/run.mjs:1', 'src/lib.ts:1', 'src/lib.rs:2', 'src/said.rs:1', 'src/said.rs:2', '.github/workflows/tag.yml:1'],
  )
})

test("tests, a Rust file's test module and code that reads fields are left alone", () => {
  const hits = found({
    'src/lib.test.mjs': "assert.ok(error.message.includes('wording a person reads'))\n",
    'packages/cli/tests/run.rs': 'assert!(error.to_string().contains("x"));\n',
    'src/tested.rs': 'fn f() {}\n#[cfg(test)]\nmod tests {\n    fn t() { assert!(error.to_string().contains("x")); }\n}\n',
    'src/fields.ts': "if (report.code === 'NOT_COMPARABLE' && report.part === 'definition') redefine()\n",
  })
  assert.deepEqual(hits, [])
})

test('a match fails unless an entry for its file allows the text it reads, and an entry that allows nothing fails', () => {
  const hits = found({'src/lib.ts': "const exists = error.message.includes('already exists')\n"})
  const allowed = {path: 'src/lib.ts', match: "includes('already exists')", kind: 'third-party', reason: 'no code'}
  assert.deepEqual(problems(hits, [allowed]), [])
  const [unallowed] = problems(hits, [])
  assert.match(unallowed, /^src\/lib\.ts:1: matches the words of a message .*decision 0234/u)
  const stale = {path: 'src/gone.ts', match: 'stderr.includes(', kind: 'follow-up', reason: 'fixed since'}
  assert.deepEqual(problems(hits, [allowed, stale]), ['.error-text.yaml: src/gone.ts no longer reads "stderr.includes("; remove the entry'])
})
