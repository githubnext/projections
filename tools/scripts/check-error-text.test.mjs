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
    '.github/workflows/tag.yml': '    - run: |\n        if [[ "$found" == *"(HTTP 404)"* ]]; then\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    ['src/run.mjs:1', 'src/lib.ts:1', 'src/lib.rs:2', 'src/said.rs:1', 'src/said.rs:2', '.github/workflows/tag.yml:2'],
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
    '.github/workflows/delete.yml': '    - run: |\n        elif [[ "$output" != *"Could not find"* ]]; then\n',
    'src/trimmed.ts': "const exists = result.stderr.trim().includes('already exists')\n",
    'src/wrapped.ts': 'if (/cancelled/u.test(String(\n  error.message\n))) stop()\n',
    'src/trimmed.rs': 'if "cancelled" == error.to_string().trim() {}\nlet gone = stderr.trim().to_lowercase().contains("not found");\n',
    '.github/workflows/same.yml':
      '    - run: |\n        if [[ "$stderr" == "already exists" ]]; then\n        if [ "cancelled" != "$output" ]; then\n',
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
      '.github/workflows/delete.yml:2',
      'src/trimmed.ts:1',
      'src/wrapped.ts:1',
      'src/trimmed.rs:1',
      'src/trimmed.rs:2',
      '.github/workflows/same.yml:2',
      '.github/workflows/same.yml:3',
    ],
  )
})

test('code after a test-only item in a Rust file is still checked, whatever braces its strings hold', () => {
  const hits = found({
    'src/words.rs': '#[cfg(test)]\nmod tests;\n\nfn gone(stderr: &str) -> bool {\n    stderr.contains("HTTP 404")\n}\n',
    'src/between.rs':
      '#[cfg(test)]\n#[allow(dead_code)]\nfn helper() {\n    let _ = stderr.contains("x");\n}\n\nfn real() -> bool { stderr.contains("y") }\n',
    'src/same-line.rs': '#[cfg(test)] mod tests;\nfn real() -> bool { stderr.contains("a") }\n',
    'src/signature.rs':
      '#[cfg(test)]\nfn helper(\n    error: &str,\n) -> bool {\n    error.contains("test only")\n}\nfn real() -> bool { stderr.contains("b") }\n',
    'src/nested.rs': '#[cfg(test)]\nmod tests {\n    /* outer /* inner */ { */\n}\nfn real() -> bool { stderr.contains("c") }\n',
    'src/mentioned.rs': '// Skips #[cfg(test)] items.\nfn real() -> bool { stderr.contains("d") }\n',
    'src/braces.rs':
      '#[cfg(test)]\nmod tests {\n    fn t() {\n        assert_eq!("{", r#"{"#); // {\n        let _ = \'{\';\n    }\n}\n\nfn real() -> bool { stderr.contains("z") }\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    [
      'src/words.rs:5',
      'src/between.rs:7',
      'src/same-line.rs:2',
      'src/signature.rs:7',
      'src/nested.rs:5',
      'src/mentioned.rs:2',
      'src/braces.rs:9',
    ],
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
    '.github/workflows/status.yml': '    - run: |\n        if [ "$status" != "404" ]; then\n',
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

test('an entry allows as many reads as its count, so another copy of an allowed read fails', () => {
  const read = "error.message.includes('already exists')"
  const hits = found({'src/lib.ts': `const a = ${read}\nconst b = ${read}\n`})
  const entry = {path: 'src/lib.ts', match: read, kind: 'third-party', reason: 'no code'}
  assert.match(problems(hits, [entry]).join('\n'), /reads .* 2 times, but its entry allows 1/u)
  assert.deepEqual(problems(hits, [{...entry, count: 2}]), [])
  assert.match(problems(hits, [{...entry, count: 3}]).join('\n'), /2 times, but its entry allows 3/u)
})

test('a read is found whatever whitespace its calls and fields hold, in every form a comparison takes', () => {
  const hits = found({
    'src/spaced.ts':
      "const a = stderr.trim(\n).includes('cancelled')\nif (/cancelled/u.test(result\n  .stderr)) stop()\nif ('cancelled' === result\n  .stderr) stop()\n",
    'src/spaced.rs':
      'let a = stderr.trim(\n).contains("cancelled");\nif "cancelled" == error\n    .to_string() {}\nif format!("{error:#}") == "cancelled" {}\nif "cancelled" == format!("{error}") {}\n',
    '.github/workflows/quoted.yml':
      '    - run: |\n        if [ "$output" = \'already exists\' ]; then\n        if [[ "$output" == *cancelled* ]]; then\n        if [[ "$stderr" != *\'gone\'* ]]; then\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    [
      'src/spaced.ts:1',
      'src/spaced.ts:3',
      'src/spaced.ts:5',
      'src/spaced.rs:1',
      'src/spaced.rs:3',
      'src/spaced.rs:5',
      'src/spaced.rs:6',
      '.github/workflows/quoted.yml:2',
      '.github/workflows/quoted.yml:3',
      '.github/workflows/quoted.yml:4',
    ],
  )
})

test('words in a comment or a string are not read, and a regular expression holding // hides no code', () => {
  const hits = found({
    'src/said.ts':
      "// error.message.includes('cancelled')\n/* stderr.includes('x') */\nconst example = \"error.message.includes('cancelled')\"\nconst url = /https?:\\/\\//u\nconst real = error.message.includes('y')\n",
    'src/said.rs': '// stderr.contains("x")\nlet example = "stderr.contains(\\"x\\")";\nlet real = stderr.contains("y");\n',
    '.github/workflows/noted.yml': '    - run: |\n        # [[ "$output" == *"gone"* ]]\n',
    'src/array.rs':
      '#[cfg(test)]\nfn helper(bytes: &[u8; 1]) -> bool {\n    stderr.contains("test only")\n}\nfn real() -> bool { stderr.contains("z") }\n',
    'src/versions.yml': '        if [[ "$VERSION" == *-* ]]; then\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    ['src/said.ts:5', 'src/said.rs:3', 'src/array.rs:5'],
  )
})

test('a literal with escaped quotes is still a literal, and a raw string ends at its own delimiter however long', () => {
  const hashes = '#'.repeat(90)
  const hits = found({
    'src/escaped.ts': "if (error.message === 'can\\'t load') stop()\nif ('can\\'t load' === error.message) stop()\n",
    'src/escaped.rs': 'if "can\\"t load" == message {}\n',
    'src/raw.rs': `#[cfg(test)]\nfn t() {\n    let _ = r${hashes}"{ " still raw {"${hashes};\n}\nfn real() -> bool { stderr.contains("x") }\n`,
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    ['src/escaped.ts:1', 'src/escaped.ts:2', 'src/escaped.rs:1', 'src/raw.rs:5'],
  )
})

test('what only looks like a read is left alone, and a read beside it still found', () => {
  const hits = found({
    'src/hidden.ts': "// .test(\nconst real = error.message.includes('cancelled')\n",
    'src/page.tsx':
      "const example = <code title=\"stderr.includes('x')\">error.message.includes('cancelled')</code>\nconst real = stderr.includes('y')\n",
    'src/condition.ts': "if (ready) /https?:\\/\\//u.test(url); const bad = error.message.includes('cancelled')\n",
    'src/quoted.rs': 'let example = "reason.contains(\\"x\\")";\nif stderr == r#"cancelled"# {}\nif r#"cancelled"# == stderr {}\n',
    'src/signature.rs':
      '#[cfg(test)]\nfn helper(stderr: &str, bytes: [u8; { 1 + 1 }]) -> bool { stderr.contains("test only") }\nfn real() -> bool { stderr.contains("z") }\n',
    '.github/workflows/echo.yml':
      '    - run: |\n        echo done # [[ "$output" == *"gone"* ]]\n        echo \'[[ "$output" == *"gone"* ]]\'\n        if [[ "$output" == *"gone"* ]]; then\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    [
      'src/hidden.ts:2',
      'src/page.tsx:2',
      'src/condition.ts:1',
      'src/quoted.rs:2',
      'src/quoted.rs:3',
      'src/signature.rs:3',
      '.github/workflows/echo.yml:4',
    ],
  )
})

test('line breaks, comments and look-alike syntax hide no read', () => {
  const hits = found({
    'src/broken.ts': "if (/cancelled/u.\n  test(error.message)) stop()\nconst a = error.message /* diagnostic */ .includes('cancelled')\n",
    'src/division.ts': "const share = total            / divider; const b = error.message.includes('x')\n",
    'src/commented.ts': "const re = /* urls */ /https?:\\/\\//u; const c = error.message.includes('y')\n",
    'src/generic.tsx': "const identity = <T,>(value: T) => value\nconst d = error.message.includes('cancelled')\n",
    'src/display.rs': 'if "gone" == make_error().to_string() {}\nif make_error().to_string() == "gone" {}\n',
    '.github/workflows/globbed.yml': '    - run: |\n        if [[ "$output" = *"gone"* ]]; then exit 1; fi\n',
    '.github/workflows/printed.yml':
      '    - name: \'[[ "$output" == *"gone"* ]]\'\n      run: |\n        printf \'%s\\n\' \'first\n        [[ "$output" == *"gone"* ]]\n        last\'\n        if [[ "$output" == *"here"* ]]; then exit 1; fi\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    [
      'src/broken.ts:1',
      'src/broken.ts:3',
      'src/division.ts:1',
      'src/commented.ts:1',
      'src/generic.tsx:2',
      'src/display.rs:1',
      'src/display.rs:2',
      '.github/workflows/globbed.yml:2',
      '.github/workflows/printed.yml:6',
    ],
  )
})

test('wide characters, const generics, postfix operators, object literals and shell quoting hide no read', () => {
  const hits = found({
    'src/wide.ts': "if (/*😀*/'gone' === stderr) stop()\n",
    'src/postfix.ts':
      "const share = total++ / divisor; const a = error.message.includes('gone')\nconst b = {x: 1} / 2; const c = error.message.includes('gone')\n",
    'src/generic.rs':
      '#[cfg(test)]\nfn helper(stderr: &str) -> Foo<{ 1 + 1 }> {\n    stderr.contains("test only");\n    todo!()\n}\nfn real() -> bool { stderr.contains("z") }\n',
    '.github/workflows/indented.yml': '    - run: |2\n        if [[ "$output" == *"gone"* ]]; then exit 1; fi\n',
    '.github/workflows/inline.yml': '    - run: \'if [[ "$output" == *"gone"* ]]; then exit 1; fi\'\n',
    'scripts/substituted.sh': 'echo "$(if [[ $stderr == *gone* ]]; then printf x; fi)"\n',
    'scripts/heredoc.sh':
      'cat <<\'DOC\'\n[[ "$output" == *"gone"* ]]\nDOC\ncat <<DOC\nplain [[ "$output" == *"shown"* ]] $(if [[ $stderr == *run* ]]; then echo; fi)\nDOC\n',
  })
  assert.deepEqual(
    hits.map(hit => `${hit.path}:${hit.line}`),
    [
      'src/wide.ts:1',
      'src/postfix.ts:1',
      'src/postfix.ts:2',
      'src/generic.rs:6',
      '.github/workflows/indented.yml:2',
      '.github/workflows/inline.yml:1',
      'scripts/substituted.sh:1',
      'scripts/heredoc.sh:5',
    ],
  )
})
