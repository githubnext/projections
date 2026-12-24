import assert from 'node:assert/strict'
import test from 'node:test'
import {codeOnly, findings, marked, read, withoutTests} from './check-network.mjs'

test('the literals only the gate may write are found', () => {
  assert.deepEqual(findings('let argv = ["gh", "api", path];'), [1])
  assert.deepEqual(findings('fn run() {\n    git(&["fetch", "origin"]);\n}\n'), [2])
  // Other words, or the words inside longer strings, aren't.
  assert.deepEqual(findings('let helper = "credential.helper=!gh auth git-credential";\nlet name = "ghost";'), [])
  assert.deepEqual(findings('let strategy = "clone"; // "fetch" in a comment is still a literal'), [1])
})

test('a test module is left out, and the lines after it keep their numbers', () => {
  const text = [
    'fn a() {}',
    '#[cfg(test)]',
    'mod tests {',
    '    #[test]',
    '    fn b() { let _ = ["gh"]; }',
    '}',
    'fn c() { let _ = "fetch"; }',
  ].join('\n')
  assert.deepEqual(findings(text), [7])
  assert.equal(withoutTests(text).split('\n').length, 7)
  // `#[cfg(test)] mod tests;` holds no code here.
  assert.deepEqual(findings('#[cfg(test)]\nmod tests;\nconst GH: &str = "gh";'), [3])
})

test("braces in strings, characters and comments don't end a test module early or late", () => {
  const text = [
    '#[cfg(test)]',
    'mod tests {',
    '    fn a() { let _ = "{"; let _ = \'{\'; let _ = r#"}"#; }',
    '    // }',
    '    /* { */',
    "    fn b<'a>(x: &'a str) -> &'a str { x }",
    '}',
    'fn c() { let _ = "gh"; }',
  ].join('\n')
  assert.deepEqual(findings(text), [8])
  assert.equal(codeOnly('let x = "a{b"; // }').trim(), 'let x = "   ";')
})

test('the gate, test files and code outside the CLI are not read', () => {
  assert.equal(read('packages/cli/src/pull_request.rs'), true)
  assert.equal(read('packages/cli/src/ci_artifacts/github.rs'), true)
  for (const path of [
    'packages/cli/src/network.rs',
    'packages/cli/src/network/tests.rs',
    'packages/cli/src/runtime/partial/tests.rs',
    'packages/cli/src/test_support.rs',
    'packages/cli/tests/execution.rs',
    'packages/extractors/go-support/src/lib.rs',
    'packages/cli/src/help.md',
  ]) {
    assert.equal(read(path), false, path)
  }
})

test('a test that needs the network is counted by its marker', () => {
  assert.equal(marked('#[test]\n#[ignore = "network"]\nfn a() {}\n#[ignore = "slow"]\nfn b() {}\n#[ignore="network"]\nfn c() {}'), 2)
  assert.equal(marked('#[ignore]\nfn d() {}'), 0)
  assert.equal(marked('if std::env::var_os("PROJECTIONS_TEST_WITHOUT_NETWORK").is_some() {\n    return;\n}'), 1)
})
