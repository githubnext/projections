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

test('a test-only field or variant ends the item there, and the code after its scope is still read', () => {
  const text = [
    'pub struct Recording {',
    '    pub frames: Vec<u8>,',
    '    #[cfg(test)]',
    '    navigations: usize,',
    '}',
    '',
    'fn record(program: &str) {',
    '    Command::new(program).spawn();',
    '}',
    'enum Kind {',
    '    #[cfg(test)]',
    '    Fake(Vec<(u8, u8)>),',
    '    Real',
    '}',
    'fn again() { Command::new("git"); }',
    'struct Last {',
    '    #[cfg(test)]',
    '    only: u8',
    '}',
    'fn last() { Command::new("cp"); }',
  ].join('\n')
  assert.deepEqual(findings(text, rust), [8, 15, 20])
  assert.equal(rustWithoutTests(text).split('\n')[4], '}')
})

test("a test-only item's generics, where clause, closure types and nested modules stay inside it", () => {
  const text = [
    '#[cfg(test)]',
    'fn fixture<T, U: Into<Vec<u8>>>(program: T) -> Result<Vec<U>, ()> where T: AsRef<str>, U: Default {',
    '    Command::new(program.as_ref());',
    '    if 1 < 2 && 3 > 2 { let _ = |x: u8| -> u8 { x }; }',
    '    Ok(vec![])',
    '}',
    'fn generic() { Command::new("a"); }',
    'struct Hooks {',
    '    #[cfg(test)]',
    '    hook: Option<Box<dyn Fn(&str) -> Vec<u8> + Send>>,',
    '    real: u8,',
    '}',
    'fn field() { Command::new("b"); }',
    '#[cfg(test)]',
    '#[expect(',
    '    clippy::disallowed_methods,',
    '    reason = "fixtures"',
    ')]',
    'mod outer {',
    '    mod inner { fn c() { Command::new("c"); } }',
    '    const LIMIT: usize = 1 << 3;',
    '}',
    'fn nested() { Command::new("d"); }',
    '#[cfg(test)]',
    'static HELD: Mutex<Vec<u8>> = Mutex::new(Vec::new());',
    'fn held() { Command::new("e"); }',
  ].join('\n')
  assert.deepEqual(findings(text, rust), [7, 13, 23, 26])
})

test('test files, the chokepoint and code outside the CLI are not read', () => {
  assert.equal(rust.read('packages/cli/src/doctor/go.rs'), true)
  assert.equal(rust.read('packages/cli/src/runtime/process.rs'), true)
  for (const path of [
    'packages/cli/src/runtime/process/tests.rs',
    'packages/cli/src/runtime/process/program_tests.rs',
    'packages/cli/src/test_support.rs',
    'packages/cli/src/explore/nestjs/tests.rs',
    'packages/cli/tests/execution.rs',
    'packages/cli/build.rs',
    'packages/extractors/sdk/src/process.rs',
  ]) {
    assert.equal(rust.read(path), false, path)
  }
  assert.equal(rustTestFile('packages/cli/src/runtime/process/launch.rs'), false)
  assert.equal(rust.chokepoint, 'packages/cli/src/runtime/process/launch.rs')
})
