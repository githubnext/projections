import assert from 'node:assert/strict'
import test from 'node:test'
import {
  csharpTestFile,
  elixirTestFile,
  findings,
  goTestFile,
  javaTestFile,
  languages,
  phpTestFile,
  pythonTestFile,
  rubyTestFile,
  exemptions,
  rustTestFile,
  rustWithoutTests,
  scriptTestFile,
  swiftTestFile,
} from './check-processes.mjs'

const rust = languages.find(language => language.name === 'Rust')
const script = languages.find(language => language.name === 'TypeScript and JavaScript')
const python = languages.find(language => language.name === 'Python')
const go = languages.find(language => language.name === 'Go')
const csharp = languages.find(language => language.name === 'C#')
const java = languages.find(language => language.name === 'Java')
const ruby = languages.find(language => language.name === 'Ruby')
const php = languages.find(language => language.name === 'PHP')
const elixir = languages.find(language => language.name === 'Elixir')
const swift = languages.find(language => language.name === 'Swift')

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

test('Rust anywhere is read, its tests and the exemptions aside', () => {
  assert.equal(rust.read('packages/cli/src/doctor/go.rs'), true)
  assert.equal(rust.read('packages/engine/src/lib.rs'), true)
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
    'packages/vendor/starlark/build.rs',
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

test('TypeScript and Python anywhere are read, their tests and the exemptions aside', () => {
  for (const path of [
    'packages/sdk/src/extractor/tool-runner.ts',
    'packages/extractors/typescript-support/src/listing.ts',
    'packages/extractors/prisma-typescript/src/read.ts',
    'packages/integrations/vscode/src/runner.ts',
    'packages/integrations/github-action/src/collect.mjs',
    'packages/engine/js/src/native.ts',
    'packages/comparators/runtime/js/src/node.ts',
    'packages/host/core/src/index.ts',
  ]) {
    assert.equal(script.read(path), true, path)
  }
  for (const path of [
    'packages/sdk/conformance/driver.mjs',
    'packages/sdk/test/launch.test.ts',
    'packages/extractors/typescript-support/scripts/build.mjs',
    'packages/cli/node/extractor.mjs',
    'packages/integrations/vscode/scripts/package.mjs',
    'packages/integrations/github-action/test/e2e/fixture.mjs',
    'packages/renderers/graph/fixtures/make-sources.mjs',
    'packages/renderers/testing/playwright/server.ts',
    'tools/cli/src/launch.ts',
    'examples/extractors/test-support.mjs',
    '.github/projections/self-topology/files.mjs',
    'eslint.config.js',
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
  // A package's scripts/ is a build script; a scripts/ in what it ships is read.
  assert.equal(script.read('packages/host/core/src/scripts/run.ts'), true)
  assert.deepEqual(script.chokepoints, [
    'packages/sdk/src/extractor/launch.ts',
    'packages/extractors/typescript-support/src/launch.ts',
    'packages/integrations/vscode/src/launch.ts',
    'packages/integrations/copilot-canvas/extension.mjs',
    'packages/integrations/github-action/src/launch.mjs',
    'packages/engine/js/src/launch.ts',
    'packages/comparators/runtime/js/src/launch.ts',
  ])
  assert.deepEqual(python.chokepoints, ['packages/cli/python/projections/_launch.py'])
})

test('a Go process start outside the chokepoint is found', () => {
  const text = [
    'command := exec.Command("git", "status")',
    'command = exec.CommandContext(ctx, "go")',
    'command = &exec.Cmd{Path: "/bin/sh"}',
    'process, err := os.StartProcess("/bin/sh", nil, attributes)',
    'err = syscall.Exec("/bin/sh", nil, nil)',
    'pid, err := syscall.ForkExec("/bin/sh", nil, nil)',
    'import run "os/exec"',
    // A comment's opening in a string or a raw string opens none.
    'opener, raw := "/*", `//`; command = exec.Command("git")',
  ].join('\n')
  assert.deepEqual(findings(text, go), [1, 2, 3, 4, 5, 6, 7, 8])
})

test('a Go comment, a string or an exit error starts nothing', () => {
  const text = [
    '// exec.Command("git") would search this process\'s PATH',
    '/* os.StartProcess( */',
    'import "os/exec"',
    'const advice = "use extractor.NewLaunch, not exec.Command"',
    'var exited *exec.ExitError',
    'func gitCommand(directory string) *exec.Cmd {\n\tcommand := extractor.NewLaunch("", "git")',
    "var quote = '\"'",
    'command := extractor.NewLaunch("Reading the revision with Git", "git")',
  ].join('\n')
  assert.deepEqual(findings(text, go), [])
})

test('Go tests, the conformance driver and the starter template are not read', () => {
  assert.equal(go.read('packages/extractors/sdk-go/goprogram/tool.go'), true)
  assert.equal(go.read('packages/extractors/sdk-go/extractor/tool_run.go'), true)
  for (const path of [
    'packages/extractors/sdk-go/extractor/tool_test.go',
    'packages/extractors/sdk-go/internal/conformance/failures.go',
    'packages/cli/templates/extract.go',
  ]) {
    assert.equal(go.read(path), false, path)
  }
  assert.equal(goTestFile('packages/extractors/sdk-go/extractor/launch.go'), false)
  assert.deepEqual(go.chokepoints, ['packages/extractors/sdk-go/extractor/launch.go'])
})

test('a C# process start outside the chokepoint is found, and a start info alone starts nothing', () => {
  const text = [
    'using var git = Process.Start(start);',
    'var process = new System.Diagnostics.Process { StartInfo = start };',
    'var other = new Process();',
    'var start = new ProcessStartInfo("git") { RedirectStandardOutput = true };',
    '// Process.Start(start) would start it unrecorded',
    'var said = @"a ""quoted"" // not a comment"; var git2 = Process.Start(start);',
    'var process3 = Launch.Start(start, "Reading the revision with Git", out var started);',
  ].join('\n')
  assert.deepEqual(findings(text, csharp), [1, 2, 3, 6])
  assert.equal(csharp.read('packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Processes/ToolRunner.cs'), true)
  for (const path of [
    'packages/extractors/sdk-dotnet/test/GitHubNext.Projections.Extractor.Tests/PathsTests.cs',
    'packages/extractors/sdk-dotnet/conformance/Families/Result.cs',
  ]) {
    assert.equal(csharp.read(path), false, path)
  }
  assert.equal(csharpTestFile('packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Processes/Launch.cs'), false)
})

test('a Java process start outside the chokepoint is found, and a builder or a thread alone starts nothing', () => {
  const text = [
    'Process git = new ProcessBuilder("git", "status").start();',
    'Process old = Runtime.getRuntime().exec(new String[] {"git"});',
    'List<Process> all = ProcessBuilder.startPipeline(builders);',
    'ProcessBuilder builder = new ProcessBuilder(command).directory(directory.toFile());',
    'thread.start();',
    'new Thread(task).start();',
    '// builder.start() would start it unrecorded',
    'String block = """',
    '    builder.start() in a text block',
    '    """; Launch.Start start = Launch.start(builder, "Reading the revision with Git");',
  ].join('\n')
  assert.deepEqual(findings(text, java), [1, 2, 3, 9])
  assert.equal(java.read('packages/extractors/sdk-java/extractor/src/main/java/com/githubnext/projections/extractor/ToolRunner.java'), true)
  for (const path of [
    'packages/extractors/sdk-java/Build.java',
    'packages/extractors/sdk-java/extractor/src/test/java/com/githubnext/projections/extractor/GitObjectsTest.java',
    'packages/extractors/sdk-java/spring-routes/tests/Check.java',
    'packages/extractors/sdk-java/conformance/src/main/java/com/githubnext/projections/extractor/conformance/ResultFamily.java',
  ]) {
    assert.equal(java.read(path), false, path)
  }
  assert.equal(javaTestFile('packages/extractors/sdk-java/extractor/src/main/java/com/githubnext/projections/extractor/Launch.java'), false)
})

test('a Ruby process start outside the chokepoint is found', () => {
  const text = [
    'output, status = Open3.capture2e("git", "status")',
    'system("git", "status", exception: true)',
    'pid = Process.spawn(environment, "git", chdir: root)',
    'listing = `git ls-files`',
    'listing = %x(git ls-files)',
    'IO.popen(["git", "status"]) { |io| io.read }',
    'exec "git", "status"',
    'Kernel.spawn("git")',
  ].join('\n')
  assert.deepEqual(findings(text, ruby), [1, 2, 3, 4, 5, 6, 7, 8])
})

test('a Ruby comment, string, regular expression, heredoc or method of the same name starts nothing', () => {
  const text = [
    '# `git` runs with Open3.capture3(command)',
    'advice = "use Launch, not system(\'git\') or `git`"',
    'FORBIDDEN = /[<>:"|?*`]/',
    'text = <<~TEXT',
    '  Process.spawn("git") in a heredoc',
    'TEXT',
    'def exec(query) = query',
    'connection.exec("SELECT 1")',
    'options = {spawn: true, system: nil}',
    '=begin',
    'system("git")',
    '=end',
    'words = %w[system spawn exec]',
  ].join('\n')
  assert.deepEqual(findings(text, ruby), [])
})

test('a PHP process start outside the chokepoint is found', () => {
  const text = [
    '$process = proc_open([$git, "status"], $descriptors, $pipes);',
    '$listing = shell_exec("git ls-files");',
    'exec("git status", $output, $status);',
    '\\passthru("git status");',
    '$listing = `git ls-files`;',
    'pcntl_exec("/usr/bin/git", ["status"]);',
    "$handle = popen('git status', 'r');",
    'system("git status");',
  ].join('\n')
  assert.deepEqual(findings(text, php), [1, 2, 3, 4, 5, 6, 7, 8])
})

test('a PHP comment, string, heredoc, attribute or method of the same name starts nothing', () => {
  const text = [
    '// proc_open([$git]) would start it unrecorded',
    '# shell_exec("git")',
    '#[Attribute] final class Launch {}',
    '$advice = "use Launch::start, not proc_open(\'git\') or `git`";',
    '$statement->exec("SELECT 1");',
    'public static function exec(array $command): void {}',
    '$text = <<<TEXT',
    '    system("git") in a heredoc',
    '    TEXT;',
  ].join('\n')
  assert.deepEqual(findings(text, php), [])
})

test('an Elixir process start outside the chokepoint is found', () => {
  const text = [
    '{output, 0} = System.cmd("git", ["status"])',
    'port = Port.open({:spawn_executable, git}, [:binary])',
    'listing = :os.cmd(~c"git ls-files")',
    'System.shell("git status")',
    'port = :erlang.open_port({:spawn, ~c"git"}, [])',
  ].join('\n')
  assert.deepEqual(findings(text, elixir), [1, 2, 3, 4, 5])
})

test('an Elixir comment, string, heredoc, sigil or character starts nothing', () => {
  const text = [
    '# System.cmd("git") would start it unrecorded',
    'advice = "use Projections.Launch, not System.cmd"',
    '@doc """',
    'Port.open({:spawn_executable, git}) in a heredoc',
    '"""',
    'pattern = ~r/System\\.cmd|"/',
    'hash = ?#',
    'quote = ?"',
    'Projections.Launch.cmd("Reading the revision with Git", git, ["ls-files"])',
  ].join('\n')
  assert.deepEqual(findings(text, elixir), [])
})

test('a Swift process start outside the chokepoint is found', () => {
  const text = [
    'let process = Process()',
    'let other = Foundation.Process()',
    'try Process.run(url, arguments: ["status"])',
    'let task = NSTask()',
    'posix_spawn(&pid, path, nil, nil, argv, envp)',
    'let pipe = popen("git status", "r")',
  ].join('\n')
  assert.deepEqual(findings(text, swift), [1, 2, 3, 4, 5, 6])
})

test('a Swift comment, string or name that holds Process starts nothing', () => {
  const text = [
    '// let process = Process() would start it unrecorded',
    '/* outer /* Process() nested */ still a comment: Process() */',
    'let advice = "use Launch, not Process()"',
    'let raw = #"a "Process()" raw string"#',
    'let block = """',
    '    Process() in a multiline string',
    '    """',
    'let pid = ProcessInfo.processInfo.processIdentifier',
    'func isProcess(_ value: Any) -> Bool { false }',
    'let process: Process? = nil',
  ].join('\n')
  assert.deepEqual(findings(text, swift), [])
})

test('the Ruby, PHP, Elixir and Swift sources read are the SDKs and the built-ins, tests, drivers and scripts aside', () => {
  assert.equal(ruby.read('packages/extractors/sdk-ruby/lib/githubnext/projections/tools.rb'), true)
  assert.equal(ruby.read('packages/extractors/sdk-ruby/rails/lib/githubnext/projections/rails/routes.rb'), true)
  assert.equal(php.read('packages/extractors/sdk-php/src/ToolRunner.php'), true)
  assert.equal(php.read('packages/extractors/sdk-php/cmd/laravel-routes/main.php'), true)
  assert.equal(elixir.read('packages/extractors/sdk-elixir/lib/projections/git.ex'), true)
  assert.equal(elixir.read('packages/extractors/sdk-elixir/cmd/ecto-schema/main.exs'), true)
  assert.equal(swift.read('packages/extractors/sdk-swift/Sources/ProjectionsExtractor/Platform/ToolRunner.swift'), true)
  assert.equal(swift.read('packages/extractors/swift-api/Sources/ProjectionsSwiftAPI/Build.swift'), true)
  for (const [language, path] of [
    [ruby, 'packages/extractors/sdk-ruby/test/tools_test.rb'],
    [ruby, 'packages/extractors/sdk-ruby/conformance/driver.rb'],
    [php, 'packages/extractors/sdk-php/tests/GitTreeTest.php'],
    [php, 'packages/extractors/sdk-php/scripts/lint.php'],
    [php, 'packages/extractors/php-public-api/tests/fixtures/corpus/packages/sdk/src/TokenWeights.php'],
    [elixir, 'packages/extractors/sdk-elixir/test/tool_test.exs'],
    [elixir, 'packages/extractors/sdk-elixir/conformance/driver.ex'],
    [swift, 'packages/extractors/sdk-swift/Tests/ProjectionsExtractorTests/Watchdog.swift'],
    [swift, 'packages/extractors/sdk-swift/Conformance/Sources/ProjectionsConformance/ResultFamily.swift'],
    [swift, 'packages/extractors/sdk-swift/Package.swift'],
    [swift, 'packages/cli/templates/swift/Extract.swift'],
  ]) {
    assert.equal(language.read(path), false, path)
  }
  for (const [testFile, path] of [
    [rubyTestFile, 'packages/extractors/sdk-ruby/lib/githubnext/projections/launch.rb'],
    [phpTestFile, 'packages/extractors/sdk-php/src/Launch.php'],
    [elixirTestFile, 'packages/extractors/sdk-elixir/lib/projections/launch.ex'],
    [swiftTestFile, 'packages/extractors/sdk-swift/Sources/ProjectionsExtractor/Platform/Launch.swift'],
  ]) {
    assert.equal(testFile(path), false, path)
  }
})

test('every exemption names its paths and says why in one line', () => {
  for (const exemption of exemptions) {
    assert.ok(exemption.paths.trim(), 'paths')
    assert.match(exemption.reason, /^[A-Z][^\n]+[^.]$/u, exemption.paths)
  }
  for (const path of [
    'tools/scripts/lint.mjs',
    'packages/cli/build.rs',
    'packages/extractors/sdk-java/Build.java',
    'packages/extractors/sdk-swift/Package.swift',
  ]) {
    assert.ok(
      exemptions.some(exemption => exemption.matches(path)),
      path,
    )
  }
  for (const path of [
    'packages/integrations/vscode/src/launch.ts',
    'packages/cli/src/runtime/process/launch.rs',
    'packages/sdk/src/extractor/launch.ts',
  ]) {
    assert.ok(!exemptions.some(exemption => exemption.matches(path)), path)
  }
})
