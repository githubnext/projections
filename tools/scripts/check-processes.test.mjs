import assert from 'node:assert/strict'
import test from 'node:test'
import {findings, languages, rustTestFile, rustTestOnly, rustWithoutTests, undisallowed} from './check-processes.mjs'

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
    '#[cfg(test)]',
    'static SHELL: fn() -> Command = if cfg!(windows) {',
    '    || Command::new("cmd")',
    '} else {',
    '    || Command::new("sh")',
    '};',
    'fn chosen() { Command::new("f"); }',
    '#[cfg(test)]',
    'static OPTIONAL: Option<fn() -> Command> = if cfg!(windows) {',
    '    Some(|| Command::new("cmd"))',
    '} else {',
    '    Some(|| Command::new("sh"))',
    '};',
    'fn optional() { Command::new("g"); }',
  ].join('\n')
  assert.deepEqual(findings(text, rust), [7, 13, 23, 26, 33, 40])
})

test('an attribute in a comment or a string compiles nothing out', () => {
  const after = 'fn production() { Command::new("git"); }'
  for (const [name, lines] of [
    ['a block comment', ['/*', '#[cfg(test)]', '*/', after]],
    ['a line comment', ['// #[cfg(test)]', after]],
    ['a doc comment', ['/// #[cfg(test)]', after]],
    ['a string', ['const NOTE: &str = "', '#[cfg(test)]', '";', after]],
    ['a raw string', ['const NOTE: &str = r#"', '#[cfg(test)]', '"#;', after]],
  ]) {
    assert.deepEqual(findings(lines.join('\n'), rust), [lines.length], name)
  }
  // A real one, inner, compiles the whole file only for tests.
  assert.deepEqual(findings(['#![cfg(test)]', after].join('\n'), rust), [])
})

test('the arm or statement after a test-only block is read, whatever it starts with', () => {
  for (const pattern of ['(_, _)', '&None', '&&None', '[..]', '-1', '| 1 | 2', '..=5', '*x', '!x']) {
    const text = [
      'fn f() {',
      '    match pair {',
      '        #[cfg(test)]',
      '        (0, _) => {',
      '            fake()',
      '        }',
      `        ${pattern} => {`,
      '            Command::new("x");',
      '        }',
      '    }',
      '}',
    ].join('\n')
    assert.deepEqual(findings(text, rust), [8], pattern)
  }
  for (const statement of [
    '(Command::new("x")).spawn();',
    '*slot = Command::new("x");',
    '[Command::new("x")];',
    '!Command::new("x").status().is_ok();',
  ]) {
    const text = ['fn f() {', '    #[cfg(test)]', '    {', '        fake();', '    }', `    ${statement}`, '}'].join('\n')
    assert.deepEqual(findings(text, rust), [6], statement)
  }
  // A test-only arm whose body is an if/else reads on through its else, and ends there.
  const ifElse = [
    'fn f() {',
    '    match pair {',
    '        #[cfg(test)]',
    '        true => if flag {',
    '            fake()',
    '        } else {',
    '            Command::new("t");',
    '        }',
    '        false => unsafe {',
    '            Command::new("x");',
    '        }',
    '    }',
    '}',
  ].join('\n')
  assert.deepEqual(findings(ifElse, rust), [10])
  // A test-only arm whose block body a postfix carries on reads on through it, and then ends.
  const postfixed = [
    'fn f() {',
    '    match pair {',
    '        #[cfg(test)]',
    '        0 => { 0u8 }',
    '            .wrapping_add(Command::new("t").status().is_ok() as u8),',
    '        1 => {',
    '            Command::new("x");',
    '            0',
    '        }',
    '    }',
    '}',
  ].join('\n')
  assert.deepEqual(findings(postfixed, rust), [7])
  // After a test-only arm whose body is an if/else, a next arm that starts with && is its own.
  const referenced = [
    'fn f() {',
    '    match pair {',
    '        #[cfg(test)]',
    '        &&Some(_) => if flag { () } else { () }',
    '        &&None => {',
    '            Command::new("git");',
    '        }',
    '    }',
    '}',
  ].join('\n')
  assert.deepEqual(findings(referenced, rust), [6])
  // A test-only block an expression carries on stays test-only to its end.
  const carried = ['fn f() {', '    #[cfg(test)]', '    let _ = if a { 1 } else { 2 } && { Command::new("t"); true };', '}'].join('\n')
  assert.deepEqual(findings(carried, rust), [])
})

test("an inner attribute compiles only the block it's in for tests, or at the file's level the file", () => {
  const text = [
    'fn before() { Command::new("a"); }', // 1
    'mod helpers {', // 2
    '    #![cfg(test)]', // 3
    '    fn fixture() { Command::new("b"); }', // 4
    '}', // 5
    'fn between() { Command::new("c"); }', // 6
    'mod outer {', // 7
    '    fn kept() { Command::new("d"); }', // 8
    '    mod inner {', // 9
    '        #![cfg(all(test, unix))]', // 10
    '        fn fixture() { Command::new("e"); }', // 11
    '    }', // 12
    '    fn also_kept() { Command::new("f"); }', // 13
    '}', // 14
    'fn after() { Command::new("g"); }', // 15
  ].join('\n')
  assert.deepEqual(findings(text, rust), [1, 6, 8, 13, 15])
})

test("the CLI's Rust sources are read, and code outside it is not", () => {
  assert.equal(rust.read('packages/cli/src/doctor/go.rs'), true)
  assert.equal(rust.read('packages/cli/src/runtime/process.rs'), true)
  for (const path of ['packages/cli/tests/execution.rs', 'packages/cli/build.rs', 'packages/extractors/sdk/src/process.rs']) {
    assert.equal(rust.read(path), false, path)
  }
  assert.equal(rust.chokepoint, 'packages/cli/src/runtime/process/launch.rs')
})

test('a file named for tests is left out only when every declaration of it is for tests', () => {
  const files = {
    'packages/cli/src/runtime/process.rs': '#[cfg(test)]\nmod tests;\n#[cfg(all(test, unix))]\n#[path = "x.rs"]\nmod program_tests;',
    'packages/cli/src/rules_api/mod.rs': 'mod rule_tests;\npub use rule_tests::run;',
    'packages/cli/src/lib.rs': '#[cfg(test)]\nmod test_support;\npub mod explore;',
    'packages/cli/src/explore.rs': 'pub mod nestjs;',
    'packages/cli/src/explore/nestjs.rs': '#[cfg(test)]\nmod tests;',
    'packages/cli/src/runtime/process/tests.rs': 'mod helper_tests;',
    'packages/cli/src/snapshot.rs': '#[cfg(test)]\n#[allow(\n    dead_code,\n)]\nmod tests;\nmod capture;',
    'packages/cli/src/runtime/process/program.rs': 'fn f() {}\n#[cfg(test)]\n#[path = "checkout_tests.rs"]\nmod checkout;',
    'packages/cli/src/bin/lib.rs': '#[cfg(test)]\nmod test_support;',
    'packages/cli/src/runtime/fixtures.rs':
      '#[path = "fixture_tests.rs"]\n#[cfg(test)]\nmod fixture;\n#[cfg(test)]\n#[path = "other_tests.rs"]\nmod other;',
    'packages/cli/src/bin/main.rs': 'mod test_support;',
    'packages/cli/src/runtime/worker.rs': '#[cfg(windows)]\n#[path = "worker_tests.rs"]\nmod worker;',
    'packages/cli/src/runtime/both.rs': '#[cfg(test)]\n#[path = "shared_tests.rs"]\nmod shared;\n#[path = "shared_tests.rs"]\nmod again;',
  }
  const source = path => files[path]
  const tracked = Object.keys(files)
  for (const path of [
    'packages/cli/src/runtime/process/tests.rs',
    'packages/cli/src/runtime/process/program_tests.rs',
    'packages/cli/src/test_support.rs',
    'packages/cli/src/explore/nestjs/tests.rs',
    // Declared, without an attribute, by a module compiled only for tests.
    'packages/cli/src/runtime/process/tests/helper_tests.rs',
    // Declared after a test-only attribute and one that spans lines.
    'packages/cli/src/snapshot/tests.rs',
    // Declared by a test-only `#[path]` in a file beside it.
    'packages/cli/src/runtime/process/checkout_tests.rs',
    // Whichever order its `#[path]` and `#[cfg(test)]` are in.
    'packages/cli/src/runtime/fixture_tests.rs',
    'packages/cli/src/runtime/other_tests.rs',
  ]) {
    assert.equal(rustTestOnly(path, source, tracked), true, path)
  }
  // Named for tests, but compiled into every build: by its parent, by a `#[path]` for an OS, by a second `#[path]`, or
  // declared nowhere that's found.
  for (const path of [
    'packages/cli/src/rules_api/rule_tests.rs',
    'packages/cli/src/runtime/worker_tests.rs',
    'packages/cli/src/runtime/shared_tests.rs',
    'packages/cli/src/runtime/capture/tests.rs',
    // Declared for tests by one crate root, and for every build by the other.
    'packages/cli/src/bin/test_support.rs',
  ]) {
    assert.equal(rustTestOnly(path, source, tracked), false, path)
  }
  assert.equal(rustTestOnly('packages/cli/src/runtime/process/launch.rs', source), false)
  assert.equal(rustTestFile('packages/cli/src/runtime/process/launch.rs'), false)
})

test("a crate's Clippy configuration must disallow every process start but the chokepoint's", () => {
  const methods = ['std::process::Command::new', 'tokio::process::Command::new']
  const both =
    'disallowed-methods = [\n  { path = "std::process::Command::new", reason = "x" },\n  { path = "tokio::process::Command::new", reason = "x" },\n]'
  assert.deepEqual(undisallowed(both, methods), [])
  assert.deepEqual(undisallowed('disallowed-methods = [{ path = "std::process::Command::new" }]', methods), [
    'tokio::process::Command::new',
  ])
  assert.deepEqual(undisallowed('', methods), methods)
  // A commented-out entry, or one outside `disallowed-methods`, disallows nothing.
  const commented =
    'disallowed-methods = [\n  # { path = "std::process::Command::new", reason = "x" },\n  { path = "tokio::process::Command::new", reason = "a # in a reason" }, # { path = "std::process::Command::new" }\n]'
  assert.deepEqual(undisallowed(commented, methods), ['std::process::Command::new'])
  assert.deepEqual(undisallowed('disallowed-types = [{ path = "std::process::Command::new" }]', methods), methods)
  assert.deepEqual(rust.clippy, ['packages/cli/clippy.toml'])
})
