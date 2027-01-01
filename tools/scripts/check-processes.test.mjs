import assert from 'node:assert/strict'
import test from 'node:test'
import {findings, languages, rustTestFile, rustWithoutTests} from './check-processes.mjs'

const rust = languages.find(language => language.name === 'Rust')

test('a Rust process start outside the chokepoint is found', () => {
  assert.deepEqual(findings('let output = Command::new("git").output();', rust), [1])
  assert.deepEqual(findings('fn run() {\n    std::process::Command::new(program)\n        .spawn();\n}\n', rust), [2])
  assert.deepEqual(findings('let child = tokio::process::Command :: new ("node");', rust), [1])
  // The words in a string or a comment aren't a start, and the chokepoint's own function isn't either.
  assert.deepEqual(findings('let advice = "use Command::new"; // Command::new(x)\nlet found = launch("git", "Git");', rust), [])
})

test('an item compiled only for tests is left out, and the lines after it keep their numbers', () => {
  const text = [
    'fn a() {}',
    '#[cfg(test)]',
    'mod tests {',
    '    fn b() { Command::new("git"); }',
    '}',
    '#[cfg(all(test, unix))]',
    'impl Forked {',
    '    fn spawn() { Command::new("true"); }',
    '}',
    '#[cfg(not(test))]',
    'fn c() { Command::new("cp"); }',
    '#[cfg(any(test, windows))]',
    'fn d() { Command::new("taskkill"); }',
  ].join('\n')
  assert.deepEqual(findings(text, rust), [11, 13])
  assert.equal(rustWithoutTests(text).split('\n').length, 13)
  // `#[cfg(test)] mod tests;` holds no code here: the item after it is still read.
  assert.deepEqual(findings('#[cfg(test)]\nmod tests;\nfn e() { Command::new("git"); }', rust), [3])
})

test('test files, the chokepoints and code outside the CLI and the extractor crates are not read', () => {
  assert.equal(rust.read('packages/cli/src/doctor/go.rs'), true)
  assert.equal(rust.read('packages/cli/src/runtime/process.rs'), true)
  assert.equal(rust.read('packages/extractors/sdk/src/process.rs'), true)
  assert.equal(rust.read('packages/extractors/mcp/src/session.rs'), true)
  for (const path of [
    'packages/cli/src/runtime/process/tests.rs',
    'packages/cli/src/runtime/process/program_tests.rs',
    'packages/cli/src/test_support.rs',
    'packages/cli/src/explore/nestjs/tests.rs',
    'packages/cli/tests/execution.rs',
    'packages/cli/build.rs',
    'packages/extractors/sdk/src/launch/tests.rs',
    'packages/extractors/mcp/tests/session.rs',
    'packages/extractors/sdk/examples/conformance.rs',
    'packages/engine/src/lib.rs',
  ]) {
    assert.equal(rust.read(path), false, path)
  }
  assert.equal(rustTestFile('packages/cli/src/runtime/process/launch.rs'), false)
  assert.deepEqual(rust.chokepoints, ['packages/cli/src/runtime/process/launch.rs', 'packages/extractors/sdk/src/launch.rs'])
})
