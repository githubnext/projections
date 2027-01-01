import assert from 'node:assert/strict'
import test from 'node:test'
import {findings, languages, pythonTestFile, rustTestFile, rustWithoutTests, scriptTestFile} from './check-processes.mjs'

const rust = languages.find(language => language.name === 'Rust')
const script = languages.find(language => language.name === 'TypeScript and JavaScript')
const python = languages.find(language => language.name === 'Python')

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

test("a TypeScript or JavaScript process start outside the chokepoint is found, in code or in a worker's source", () => {
  assert.deepEqual(findings("import {spawnSync} from 'node:child_process'", script), [1])
  assert.deepEqual(findings('const {spawn} = require("child_process")', script), [1])
  assert.deepEqual(findings("import {execa} from 'execa'\nawait import('execa/sync')", script), [1, 2])
  assert.deepEqual(findings("const worker = String.raw`\nconst {spawn} = require('node:child_process')\n`", script), [2])
  assert.deepEqual(findings('Bun.spawn(["git"])\nBun.$`git status`\nnew Deno.Command("git")', script), [1, 2, 3])
})

test('a TypeScript comment, a regular expression or a type-only import starts nothing', () => {
  const text = [
    "// Run it with `node:child_process`'s spawn, or Bun.spawn",
    "/* 'child_process' */",
    "import type {SpawnSyncReturns} from 'node:child_process'",
    "const slashes = /\\/\\//u, quote = /'/u",
    "import {launchSync} from './launch.ts'",
  ].join('\n')
  assert.deepEqual(findings(text, script), [])
})

test('a Python process start outside the chokepoint is found, and its words in a string or comment are not', () => {
  const text = [
    'import subprocess',
    'done = subprocess.run(["git"], check=True)',
    'os.system("ls")',
    'os.execvp("git", ["git"])',
    'pty.spawn("sh")',
    'from subprocess import Popen',
    'from os import path, popen',
    'raise subprocess.CalledProcessError(1, "git")',
    '"""Runs subprocess.run(argv) for you."""  # os.system too',
  ].join('\n')
  assert.deepEqual(findings(text, python), [2, 3, 4, 5, 6, 7])
})

test('the TypeScript and Python sources read are the SDKs and the extractors, tests and drivers aside', () => {
  for (const path of [
    'packages/sdk/src/extractor/tool-runner.ts',
    'packages/extractors/typescript-support/src/listing.ts',
    'packages/extractors/prisma-typescript/src/read.ts',
  ]) {
    assert.equal(script.read(path), true, path)
  }
  for (const path of [
    'packages/sdk/conformance/driver.mjs',
    'packages/sdk/test/launch.test.ts',
    'packages/extractors/typescript-support/scripts/build.mjs',
    'packages/cli/node/extractor.mjs',
    'packages/integrations/vscode/src/runner.ts',
  ]) {
    assert.equal(script.read(path), false, path)
  }
  assert.equal(scriptTestFile('packages/sdk/src/extractor/launch.test.ts'), true)
  for (const path of [
    'packages/cli/python/projections/_tools.py',
    'packages/extractors/sdk-python/python/projections_python/api/interpreter.py',
  ]) {
    assert.equal(python.read(path), true, path)
  }
  for (const path of [
    'packages/cli/python/conformance/driver.py',
    'packages/cli/python/tests/test_tools.py',
    'packages/extractors/sdk-python/python/projections_python/_vendor/tomli/_parser.py',
    'tools/scripts/tokens/calibrate.py',
  ]) {
    assert.equal(python.read(path), false, path)
  }
  assert.equal(pythonTestFile('packages/extractors/sdk-python/python/tests/test_helper.py'), true)
  assert.deepEqual(script.chokepoints, ['packages/sdk/src/extractor/launch.ts', 'packages/extractors/typescript-support/src/launch.ts'])
  assert.deepEqual(python.chokepoints, ['packages/cli/python/projections/_launch.py'])
})
