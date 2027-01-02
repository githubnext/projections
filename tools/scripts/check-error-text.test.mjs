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

test('a read split across lines, and a comparison of words in either order, are found', () => {
  const hits = found({
    'src/chain.ts': "const exists = error.message\n  .includes('already exists')\n",
    'src/chain.rs': 'let changed = error\n    .to_string()\n    .contains("changed since");\n',
    'src/call.ts': 'if (/cancelled/u.test(\n  error.message\n)) stop()\n',
    'src/compare.ts': "if (error.message ===\n  'cancelled') stop()\n",
    'src/equal.ts': "if (error.message === 'Maximum call stack size exceeded') deep()\nif ('cancelled' !== result.stderr.trim()) go()\n",
    'src/equal.rs': 'if error.to_string() == "cancelled" {}\nif "done" != output.stdout {}\n',
    '.github/workflows/delete.yml': '        elif [[ "$output" != *"Could not find"* ]]; then\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    [
      'src/chain.ts:1',
      'src/chain.rs:2',
      'src/call.ts:1',
      'src/compare.ts:1',
      'src/equal.ts:1',
      'src/equal.ts:2',
      'src/equal.rs:1',
      'src/equal.rs:2',
      '.github/workflows/delete.yml:1',
    ],
  )
})

test('code after a test-only item in a Rust file is still checked, whatever braces its strings hold', () => {
  const hits = found({
    'src/words.rs': '#[cfg(test)]\nmod tests;\n\nfn gone(stderr: &str) -> bool {\n    stderr.contains("HTTP 404")\n}\n',
    'src/between.rs':
      '#[cfg(test)]\n#[allow(dead_code)]\nfn helper() {\n    let _ = stderr.contains("x");\n}\n\nfn real() -> bool { stderr.contains("y") }\n',
    'src/braces.rs':
      '#[cfg(test)]\nmod tests {\n    fn t() {\n        assert_eq!("{", r#"{"#); // {\n        let _ = \'{\';\n    }\n}\n\nfn real() -> bool { stderr.contains("z") }\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    ['src/words.rs:5', 'src/between.rs:7', 'src/braces.rs:9'],
  )
})

test("tests, a Rust file's test module and code that reads fields are left alone", () => {
  const hits = found({
    'src/lib.test.mjs': "assert.ok(error.message.includes('wording a person reads'))\n",
    'packages/cli/tests/run.rs': 'assert!(error.to_string().contains("x"));\n',
    'src/tested.rs': 'fn f() {}\n#[cfg(test)]\nmod tests {\n    fn t() { assert!(error.to_string().contains("x")); }\n}\n',
    'src/fields.ts': "if (report.code === 'NOT_COMPARABLE' && report.part === 'definition') redefine()\n",
    'src/codes.ts': "if (failure.reason === 'stale' || error === 'EPIPE') retry()\n",
    'src/kinds.ts': "if ('select' === message.type || message.type === 'select') pick()\n",
    'src/kinds.rs': 'if "ready" == message.code {}\n',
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

test('an entry allows only the read it is on or nearest to, so another read beside it still fails', () => {
  const hits = found({
    'src/lib.ts': "const known = error.message.includes('already exists') || error.message.includes('cancelled')\n",
    'src/retry.mjs': 'if (/Target crashed/u.test(String(error.message))) retry()\n',
  })
  const allowed = [
    {path: 'src/lib.ts', match: "includes('already exists')", kind: 'third-party', reason: 'no code'},
    {path: 'src/retry.mjs', match: 'Target crashed', kind: 'third-party', reason: 'no code'},
  ]
  const failed = problems(hits, allowed)
  assert.equal(failed.length, 1, failed.join('\n'))
  assert.match(failed[0], /^src\/lib\.ts:1: .*includes\('cancelled'\)/u)
})
